//! Local storage: atomic saves, daily backups, portable backup files and
//! attachments. Reads Keystone PM data (v1 Electron and v2) and upgrades it.
use super::dates::{iso, parse_date, period_of, today};
use super::model::*;
use super::money::Money;
use base64::Engine;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const BACKUP_FORMAT: &str = "nextlease-backup";
/// Backups made before the rename to NextLease.
const LEGACY_BACKUP_FORMAT: &str = "keystone-backup";
pub const DATA_FILE: &str = "nextlease-data.json";
const LEGACY_DATA_FILE: &str = "keystone-data.json";
const LEGACY_DIR: &str = "Keystone PM";
const KEEP_DAILY: usize = 30;

#[derive(Clone, Debug)]
pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    /// `NextLease/` in the platform data folder. On first run it takes over a
    /// Keystone PM folder, so existing firms keep their data and license.
    pub fn new() -> Store {
        if let Some(dir) = std::env::var_os("NEXTLEASE_DATA_DIR") {
            return Store { dir: PathBuf::from(dir) };
        }
        let base = if cfg!(target_os = "linux") { dirs::config_dir() } else { dirs::data_dir() };
        let base = base.unwrap_or_else(|| PathBuf::from("."));
        let store = Store { dir: base.join("NextLease") };
        if let Err(e) = store.adopt_legacy(&base.join(LEGACY_DIR)) {
            eprintln!("NextLease could not copy the Keystone PM data: {e}");
        }
        store
    }

    /// Copies records, license, attachments and backups from a Keystone PM
    /// folder. The old folder is left untouched. Returns true if anything moved.
    pub fn adopt_legacy(&self, legacy: &Path) -> Result<bool, String> {
        let old = legacy.join(LEGACY_DATA_FILE);
        if self.exists() || !old.exists() {
            return Ok(false);
        }
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        for sub in ["attachments", "auto-backups"] {
            let from = legacy.join(sub);
            if let Ok(entries) = fs::read_dir(&from) {
                fs::create_dir_all(self.dir.join(sub)).map_err(|e| e.to_string())?;
                for e in entries.flatten() {
                    let target = self.dir.join(sub).join(e.file_name());
                    if e.path().is_file() && !target.exists() {
                        fs::copy(e.path(), target).map_err(|e| e.to_string())?;
                    }
                }
            }
        }
        let license = legacy.join("license.json");
        if license.exists() && !self.dir.join("license.json").exists() {
            fs::copy(&license, self.dir.join("license.json")).map_err(|e| e.to_string())?;
        }
        // The data file goes last, so a failure above is retried next launch.
        fs::copy(&old, self.db_path()).map_err(|e| e.to_string())?;
        Ok(true)
    }

    pub fn at(dir: impl Into<PathBuf>) -> Store {
        Store { dir: dir.into() }
    }

    pub fn db_path(&self) -> PathBuf {
        self.dir.join(DATA_FILE)
    }
    pub fn backup_dir(&self) -> PathBuf {
        self.dir.join("auto-backups")
    }
    pub fn attachments_dir(&self) -> PathBuf {
        self.dir.join("attachments")
    }
    pub fn documents_dir(&self) -> PathBuf {
        self.dir.join("documents")
    }

    pub fn exists(&self) -> bool {
        self.db_path().exists()
    }

    pub fn load(&self) -> Result<Option<Db>, String> {
        let path = if self.db_path().exists() { self.db_path() } else { self.dir.join(LEGACY_DATA_FILE) };
        if !path.exists() {
            return Ok(None);
        }
        let text = fs::read_to_string(&path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        let (db, _) = parse_any(&text)?;
        Ok(Some(db))
    }

    /// Temp file + rename, so a crash never leaves a half-written file.
    pub fn save(&self, db: &Db) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(db).map_err(|e| e.to_string())?;
        write_atomic(&self.db_path(), json.as_bytes())
    }

    /// One backup per day; the most recent 30 are kept.
    pub fn daily_backup(&self) -> Result<Option<PathBuf>, String> {
        if !self.exists() {
            return Ok(None);
        }
        let dir = self.backup_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let target = dir.join(format!("nextlease-{}.json", iso(today())));
        let made = if !target.exists() {
            fs::copy(self.db_path(), &target).map_err(|e| e.to_string())?;
            Some(target)
        } else {
            None
        };
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        while files.len() > KEEP_DAILY {
            let _ = fs::remove_file(files.remove(0));
        }
        Ok(made)
    }

    pub fn latest_auto_backup(&self) -> Option<String> {
        let mut names: Vec<String> = fs::read_dir(self.backup_dir())
            .ok()?
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.ends_with(".json"))
            .collect();
        names.sort();
        names.pop()
    }

    /// A single portable file with the records and every attachment.
    pub fn export_backup(&self, db: &Db, target: &Path) -> Result<(), String> {
        let mut files = serde_json::Map::new();
        for a in &db.attachments {
            if let Ok(bytes) = fs::read(self.attachments_dir().join(&a.file)) {
                files.insert(a.file.clone(), Value::String(base64::engine::general_purpose::STANDARD.encode(bytes)));
            }
        }
        let envelope = json!({
            "format": BACKUP_FORMAT,
            "version": SCHEMA_VERSION,
            "created": chrono::Local::now().to_rfc3339(),
            "company": db.settings.company,
            "data": db,
            "files": files,
        });
        let text = serde_json::to_string(&envelope).map_err(|e| e.to_string())?;
        write_atomic(target, text.as_bytes())
    }

    /// Replaces the current data with a backup (v1 or v2). The current file is
    /// kept as `nextlease-data.json.before-restore`.
    pub fn restore(&self, source: &Path) -> Result<Db, String> {
        let text = fs::read_to_string(source).map_err(|e| format!("Cannot read the file: {e}"))?;
        let (mut db, files) = parse_any(&text)?;
        db.onboarded = true;
        fs::create_dir_all(self.attachments_dir()).map_err(|e| e.to_string())?;
        for (name, bytes) in files {
            let safe = Path::new(&name).file_name().map(|n| n.to_owned()).ok_or("Bad attachment name")?;
            fs::write(self.attachments_dir().join(safe), bytes).map_err(|e| e.to_string())?;
        }
        if self.exists() {
            let _ = fs::copy(self.db_path(), self.dir.join("nextlease-data.json.before-restore"));
        }
        self.save(&db)?;
        Ok(db)
    }

    /// Copies a file into the data folder and returns its stored name.
    pub fn import_attachment(&self, source: &Path) -> Result<(String, String), String> {
        let dir = self.attachments_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let original = source.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
        let ext = source.extension().and_then(|e| e.to_str()).map(|e| format!(".{}", e.to_ascii_lowercase())).unwrap_or_default();
        let stored = format!("{}{ext}", new_id());
        fs::copy(source, dir.join(&stored)).map_err(|e| format!("Cannot copy {original}: {e}"))?;
        Ok((original, stored))
    }

    pub fn attachment_path(&self, file: &str) -> PathBuf {
        self.attachments_dir().join(file)
    }

    pub fn write_document(&self, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let dir = self.documents_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(name);
        write_atomic(&path, bytes)?;
        Ok(path)
    }

    /// Clears records but keeps automatic backups and the license.
    pub fn erase(&self) -> Result<(), String> {
        if self.exists() {
            let _ = fs::copy(self.db_path(), self.dir.join("nextlease-data.json.before-erase"));
            fs::remove_file(self.db_path()).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

impl Default for Store {
    fn default() -> Self {
        Store::new()
    }
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| format!("Cannot write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("Cannot save {}: {e}", path.display()))
}

type Files = Vec<(String, Vec<u8>)>;

/// Reads a backup envelope, a v2 data file or a v1 (Electron) data file.
pub fn parse_any(text: &str) -> Result<(Db, Files), String> {
    let text = text.trim_start_matches('\u{feff}');
    let value: Value = serde_json::from_str(text).map_err(|_| "Not a NextLease or Keystone backup file".to_string())?;
    if matches!(value.get("format").and_then(Value::as_str), Some(BACKUP_FORMAT | LEGACY_BACKUP_FORMAT)) {
        let data = value.get("data").ok_or("The backup has no data")?;
        let (db, _) = parse_value(data.clone())?;
        let mut files = Vec::new();
        if let Some(map) = value.get("files").and_then(Value::as_object) {
            for (name, v) in map {
                let bytes = v
                    .as_str()
                    .and_then(|s| base64::engine::general_purpose::STANDARD.decode(s).ok())
                    .ok_or("A file in the backup is damaged")?;
                files.push((name.clone(), bytes));
            }
        }
        return Ok((db, files));
    }
    parse_value(value)
}

fn parse_value(value: Value) -> Result<(Db, Files), String> {
    if !value.get("properties").is_some_and(Value::is_array) {
        return Err("Not a NextLease or Keystone backup file".into());
    }
    let version = value.get("version").and_then(Value::as_u64).unwrap_or(1);
    let db = if version >= 2 {
        serde_json::from_value::<Db>(value).map_err(|e| format!("The data file is damaged: {e}"))?
    } else {
        migrate_v1(&value)
    };
    Ok((db, vec![]))
}

fn s(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}
fn num(v: &Value, k: &str) -> Option<f64> {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.trim().parse().ok(),
        _ => None,
    }
}
fn money(v: &Value, k: &str) -> Money {
    num(v, k).map(Money::from_dollars).unwrap_or_default()
}
fn date(v: &Value, k: &str) -> Option<chrono::NaiveDate> {
    v.get(k).and_then(Value::as_str).and_then(parse_date)
}
fn opt_id(v: &Value, k: &str) -> Option<Id> {
    Some(s(v, k)).filter(|x| !x.is_empty())
}
fn arr<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    v.get(k).and_then(Value::as_array).into_iter().flatten()
}

/// Upgrades the Electron app's data file (dollars as floats) to schema v2.
pub fn migrate_v1(v: &Value) -> Db {
    let mut db = Db { onboarded: true, ..Default::default() };
    let st = v.get("settings").cloned().unwrap_or(Value::Null);
    if !s(&st, "company").is_empty() {
        db.settings.company = s(&st, "company");
    }
    if !s(&st, "currency").is_empty() {
        db.settings.currency = s(&st, "currency");
    }
    if let Some(f) = num(&st, "lateFee") {
        db.settings.late_fee = Money::from_dollars(f);
    }
    if let Some(g) = num(&st, "graceDays") {
        db.settings.grace_days = g.max(0.0) as u32;
    }
    if let Some(r) = num(&st, "rentDay") {
        db.settings.rent_day = (r as u32).clamp(1, 28);
    }
    for p in arr(v, "properties") {
        db.properties.push(Property { id: s(p, "id"), name: s(p, "name"), address: s(p, "address"), kind: s(p, "type"), owner_id: None });
    }
    for u in arr(v, "units") {
        db.units.push(Unit {
            id: s(u, "id"),
            property_id: s(u, "propertyId"),
            label: s(u, "label"),
            beds: num(u, "beds"),
            baths: num(u, "baths"),
            sqft: num(u, "sqft").map(|x| x as u32),
            market_rent: money(u, "marketRent"),
            readiness: Readiness::Ready,
        });
    }
    for t in arr(v, "tenants") {
        db.tenants.push(Tenant { id: s(t, "id"), name: s(t, "name"), phone: s(t, "phone"), email: s(t, "email"), notes: s(t, "notes"), forwarding_address: String::new() });
    }
    let fallback = today();
    for l in arr(v, "leases") {
        db.leases.push(Lease {
            id: s(l, "id"),
            unit_id: s(l, "unitId"),
            tenant_id: s(l, "tenantId"),
            occupants: String::new(),
            start: date(l, "start").unwrap_or(fallback),
            end: date(l, "end"),
            rent: money(l, "rent"),
            deposit: money(l, "deposit"),
            bill_from: None,
            moved_out: None,
        });
    }
    for c in arr(v, "charges") {
        let d = date(c, "date").unwrap_or(fallback);
        let period = Some(s(c, "period")).filter(|p| p.len() == 7).unwrap_or_else(|| period_of(d));
        db.charges.push(Charge { id: s(c, "id"), lease_id: s(c, "leaseId"), kind: ChargeKind::from_key(&s(c, "type")), period, date: d, amount: money(c, "amount"), memo: s(c, "memo") });
    }
    let mut earliest = fallback;
    for p in arr(v, "payments") {
        let d = date(p, "date").unwrap_or(fallback);
        earliest = earliest.min(d);
        let memo = s(p, "memo");
        let applies_to = if memo.eq_ignore_ascii_case("deposit") { AppliesTo::Deposit } else { AppliesTo::Rent };
        db.payments.push(Payment {
            id: s(p, "id"),
            lease_id: s(p, "leaseId"),
            date: d,
            amount: money(p, "amount"),
            method: s(p, "method"),
            memo,
            applies_to,
            cash: true,
            bank_account_id: None,
            cleared: None,
            receipt_no: None,
        });
    }
    for vd in arr(v, "vendors") {
        db.vendors.push(Vendor { id: s(vd, "id"), name: s(vd, "name"), trade: s(vd, "trade"), phone: s(vd, "phone"), email: s(vd, "email"), notes: String::new() });
    }
    for w in arr(v, "workOrders") {
        db.work_orders.push(WorkOrder {
            id: s(w, "id"),
            title: s(w, "title"),
            unit_id: s(w, "unitId"),
            priority: Priority::from_key(&s(w, "priority")),
            status: WoStatus::from_key(&s(w, "status")),
            vendor_id: opt_id(w, "vendorId"),
            opened: date(w, "opened").unwrap_or(fallback),
            closed: date(w, "closed"),
            cost: num(w, "cost").map(Money::from_dollars),
            notes: s(w, "notes"),
            turnover: false,
        });
    }
    db.bank_accounts.push(BankAccount {
        id: new_id(),
        name: "Operating account".into(),
        institution: String::new(),
        last4: String::new(),
        opening_balance: Money::ZERO,
        opening_date: earliest,
    });
    db
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("nextlease-test-{name}-{}", new_id()));
        Store::at(dir)
    }

    #[test]
    fn takes_over_a_keystone_folder() {
        let legacy = temp_store("legacy");
        let mut db = Db { onboarded: true, ..Default::default() };
        db.settings.company = "Old Name PM".into();
        fs::create_dir_all(&legacy.dir).unwrap();
        fs::write(legacy.dir.join(LEGACY_DATA_FILE), serde_json::to_string(&db).unwrap()).unwrap();
        fs::write(legacy.dir.join("license.json"), r#"{"firstRun":"2026-11-01T00:00:00Z"}"#).unwrap();
        fs::create_dir_all(legacy.dir.join("attachments")).unwrap();
        fs::write(legacy.dir.join("attachments").join("a.pdf"), b"pdf").unwrap();
        let new = temp_store("new");
        assert!(new.adopt_legacy(&legacy.dir).unwrap());
        assert_eq!(new.load().unwrap().unwrap().settings.company, "Old Name PM");
        assert!(new.dir.join("license.json").exists(), "trial start carries over");
        assert!(new.attachment_path("a.pdf").exists());
        assert!(legacy.dir.join(LEGACY_DATA_FILE).exists(), "old folder untouched");
        assert!(!new.adopt_legacy(&legacy.dir).unwrap(), "only once");
        let _ = fs::remove_dir_all(&legacy.dir);
        let _ = fs::remove_dir_all(&new.dir);
    }

    #[test]
    fn migrates_electron_data() {
        let v1 = json!({
            "version": 1,
            "settings": {"company": "Gem City", "currency": "USD", "lateFee": 50, "graceDays": 5, "rentDay": 1},
            "properties": [{"id": "p", "name": "Maple", "address": "1 Main", "type": "Duplex"}],
            "units": [{"id": "u", "propertyId": "p", "label": "A", "beds": 2, "baths": 1.5, "sqft": 900, "marketRent": 1025.5}],
            "tenants": [{"id": "t", "name": "Ana", "phone": "", "email": "a@x.com"}],
            "leases": [{"id": "l", "unitId": "u", "tenantId": "t", "start": "2026-01-15", "end": null, "rent": 1000, "deposit": 1000}],
            "charges": [{"id": "c", "leaseId": "l", "type": "rent", "period": "2026-01", "date": "2026-01-15", "amount": 548.39, "memo": "Prorated"}],
            "payments": [{"id": "x", "leaseId": "l", "date": "2026-01-15", "amount": 1000, "method": "Check", "memo": "Deposit"}],
            "workOrders": [{"id": "w", "title": "Leak", "unitId": "u", "priority": "urgent", "status": "in_progress", "vendorId": "", "opened": "2026-02-01", "closed": null, "cost": null, "notes": ""}],
            "vendors": []
        });
        let (db, _) = parse_any(&v1.to_string()).unwrap();
        assert_eq!(db.version, SCHEMA_VERSION);
        assert!(db.onboarded);
        assert_eq!(db.units[0].market_rent, Money(102550));
        assert_eq!(db.charges[0].amount, Money(54839));
        assert_eq!(db.payments[0].applies_to, AppliesTo::Deposit);
        assert_eq!(db.work_orders[0].priority, Priority::Urgent);
        assert_eq!(db.work_orders[0].vendor_id, None);
        assert_eq!(db.bank_accounts.len(), 1);
        assert_eq!(db.settings.late_fee, Money(5000));
    }

    #[test]
    fn backup_round_trip_includes_attachments() {
        let a = temp_store("a");
        let b = temp_store("b");
        let mut db = Db { onboarded: true, ..Default::default() };
        db.settings.company = "Round Trip PM".into();
        let photo = std::env::temp_dir().join(format!("photo-{}.jpg", new_id()));
        fs::write(&photo, b"jpeg-bytes").unwrap();
        let (name, stored) = a.import_attachment(&photo).unwrap();
        db.attachments.push(Attachment { id: new_id(), link: LinkKind::Unit, link_id: "u".into(), name, file: stored.clone(), added: today() });
        a.save(&db).unwrap();
        let file = a.dir.join("backup.nextlease");
        a.export_backup(&db, &file).unwrap();
        let restored = b.restore(&file).unwrap();
        assert_eq!(restored.settings.company, "Round Trip PM");
        assert_eq!(fs::read(b.attachment_path(&stored)).unwrap(), b"jpeg-bytes");
        assert_eq!(b.load().unwrap().unwrap().attachments.len(), 1);
        assert!(parse_any("{\"hello\":1}").is_err());
        let _ = fs::remove_dir_all(&a.dir);
        let _ = fs::remove_dir_all(&b.dir);
        let _ = fs::remove_file(photo);
    }
}
