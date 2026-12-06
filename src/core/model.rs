//! The portfolio data file (schema v2). JSON keys are camelCase like v1.
use super::money::Money;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

pub type Id = String;

pub const SCHEMA_VERSION: u32 = 2;

pub fn new_id() -> Id {
    use rand::Rng;
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();
    (0..12).map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char).collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Db {
    pub version: u32,
    /// False until the firm finishes the welcome flow (create, import or demo).
    pub onboarded: bool,
    /// The sample portfolio is loaded.
    pub demo: bool,
    pub settings: Settings,
    pub owners: Vec<Owner>,
    pub properties: Vec<Property>,
    pub units: Vec<Unit>,
    pub tenants: Vec<Tenant>,
    pub leases: Vec<Lease>,
    pub charges: Vec<Charge>,
    pub payments: Vec<Payment>,
    pub work_orders: Vec<WorkOrder>,
    pub vendors: Vec<Vendor>,
    pub bills: Vec<Bill>,
    pub bill_payments: Vec<BillPayment>,
    pub owner_entries: Vec<OwnerEntry>,
    pub bank_accounts: Vec<BankAccount>,
    pub reconciliations: Vec<Reconciliation>,
    pub inspections: Vec<Inspection>,
    pub attachments: Vec<Attachment>,
    pub move_outs: Vec<MoveOut>,
    pub receipt_seq: u32,
}

impl Default for Db {
    fn default() -> Self {
        Db {
            version: SCHEMA_VERSION,
            onboarded: false,
            demo: false,
            settings: Settings::default(),
            owners: vec![],
            properties: vec![],
            units: vec![],
            tenants: vec![],
            leases: vec![],
            charges: vec![],
            payments: vec![],
            work_orders: vec![],
            vendors: vec![],
            bills: vec![],
            bill_payments: vec![],
            owner_entries: vec![],
            bank_accounts: vec![],
            reconciliations: vec![],
            inspections: vec![],
            attachments: vec![],
            move_outs: vec![],
            receipt_seq: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub company: String,
    pub address: String,
    pub phone: String,
    pub email: String,
    pub currency: String,
    pub late_fee: Money,
    pub grace_days: u32,
    pub rent_day: u32,
    /// Default management fee in basis points (800 = 8%).
    pub mgmt_fee_bps: u32,
    /// Default renewal increase in basis points (300 = 3%).
    pub renewal_bps: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            company: "Your Property Firm".into(),
            address: String::new(),
            phone: String::new(),
            email: String::new(),
            currency: "USD".into(),
            late_fee: Money(5000),
            grace_days: 5,
            rent_day: 1,
            mgmt_fee_bps: 800,
            renewal_bps: 300,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Owner {
    pub id: Id,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub address: String,
    /// Overrides the firm default when set.
    pub mgmt_fee_bps: Option<u32>,
    /// Cash held back from payouts for repairs.
    pub reserve: Money,
    pub notes: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Property {
    pub id: Id,
    pub name: String,
    pub address: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub owner_id: Option<Id>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
    #[default]
    Ready,
    MakeReady,
    OffMarket,
}

impl Readiness {
    pub fn label(self) -> &'static str {
        match self {
            Readiness::Ready => "Ready to rent",
            Readiness::MakeReady => "Make-ready",
            Readiness::OffMarket => "Off market",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Unit {
    pub id: Id,
    pub property_id: Id,
    pub label: String,
    pub beds: Option<f64>,
    pub baths: Option<f64>,
    pub sqft: Option<u32>,
    pub market_rent: Money,
    pub readiness: Readiness,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tenant {
    pub id: Id,
    pub name: String,
    pub phone: String,
    pub email: String,
    pub notes: String,
    pub forwarding_address: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lease {
    pub id: Id,
    pub unit_id: Id,
    pub tenant_id: Id,
    #[serde(default)]
    pub occupants: String,
    pub start: NaiveDate,
    #[serde(default)]
    pub end: Option<NaiveDate>,
    pub rent: Money,
    #[serde(default)]
    pub deposit: Money,
    /// Rent posts from this date's month (imports start billing at go-live).
    #[serde(default)]
    pub bill_from: Option<NaiveDate>,
    #[serde(default)]
    pub moved_out: Option<NaiveDate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChargeKind {
    Rent,
    Deposit,
    Late,
    Utility,
    Damage,
    Cleaning,
    Pet,
    Other,
    Credit,
    DepositApplied,
    Opening,
}

impl ChargeKind {
    pub const MANUAL: [ChargeKind; 8] = [
        ChargeKind::Other,
        ChargeKind::Utility,
        ChargeKind::Damage,
        ChargeKind::Cleaning,
        ChargeKind::Late,
        ChargeKind::Pet,
        ChargeKind::Credit,
        ChargeKind::Deposit,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ChargeKind::Rent => "Rent",
            ChargeKind::Deposit => "Security deposit",
            ChargeKind::Late => "Late fee",
            ChargeKind::Utility => "Utility",
            ChargeKind::Damage => "Damage",
            ChargeKind::Cleaning => "Cleaning",
            ChargeKind::Pet => "Pet fee",
            ChargeKind::Other => "Other",
            ChargeKind::Credit => "Credit / concession",
            ChargeKind::DepositApplied => "Deposit applied",
            ChargeKind::Opening => "Opening balance",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ChargeKind::Rent => "rent",
            ChargeKind::Deposit => "deposit",
            ChargeKind::Late => "late",
            ChargeKind::Utility => "utility",
            ChargeKind::Damage => "damage",
            ChargeKind::Cleaning => "cleaning",
            ChargeKind::Pet => "pet",
            ChargeKind::Other => "other",
            ChargeKind::Credit => "credit",
            ChargeKind::DepositApplied => "deposit_applied",
            ChargeKind::Opening => "opening",
        }
    }

    pub fn from_key(key: &str) -> ChargeKind {
        match key {
            "rent" => ChargeKind::Rent,
            "deposit" => ChargeKind::Deposit,
            "late" => ChargeKind::Late,
            "utility" => ChargeKind::Utility,
            "damage" => ChargeKind::Damage,
            "cleaning" => ChargeKind::Cleaning,
            "pet" => ChargeKind::Pet,
            "credit" => ChargeKind::Credit,
            "deposit_applied" => ChargeKind::DepositApplied,
            "opening" => ChargeKind::Opening,
            _ => ChargeKind::Other,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Charge {
    pub id: Id,
    pub lease_id: Id,
    #[serde(rename = "type")]
    pub kind: ChargeKind,
    pub period: String,
    pub date: NaiveDate,
    pub amount: Money,
    #[serde(default)]
    pub memo: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppliesTo {
    #[default]
    Rent,
    Deposit,
}

/// Money received from a resident. A negative amount is a refund paid out.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Payment {
    pub id: Id,
    pub lease_id: Id,
    pub date: NaiveDate,
    pub amount: Money,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub memo: String,
    #[serde(default)]
    pub applies_to: AppliesTo,
    /// False for opening balances that never passed through the bank.
    #[serde(default = "yes")]
    pub cash: bool,
    #[serde(default)]
    pub bank_account_id: Option<Id>,
    #[serde(default)]
    pub cleared: Option<Id>,
    #[serde(default)]
    pub receipt_no: Option<u32>,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Vendor {
    pub id: Id,
    pub name: String,
    pub trade: String,
    pub phone: String,
    pub email: String,
    pub notes: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
    Urgent,
}

impl Priority {
    pub const ALL: [Priority; 4] = [Priority::Low, Priority::Normal, Priority::High, Priority::Urgent];
    pub fn label(self) -> &'static str {
        match self {
            Priority::Low => "Low",
            Priority::Normal => "Normal",
            Priority::High => "High",
            Priority::Urgent => "Urgent",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Priority::Low => "low",
            Priority::Normal => "normal",
            Priority::High => "high",
            Priority::Urgent => "urgent",
        }
    }
    pub fn from_key(s: &str) -> Priority {
        Priority::ALL.into_iter().find(|p| p.key() == s).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WoStatus {
    #[default]
    Open,
    InProgress,
    Waiting,
    Completed,
}

impl WoStatus {
    pub const ALL: [WoStatus; 4] = [WoStatus::Open, WoStatus::InProgress, WoStatus::Waiting, WoStatus::Completed];
    pub fn label(self) -> &'static str {
        match self {
            WoStatus::Open => "Open",
            WoStatus::InProgress => "In progress",
            WoStatus::Waiting => "Waiting on parts",
            WoStatus::Completed => "Completed",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            WoStatus::Open => "open",
            WoStatus::InProgress => "in_progress",
            WoStatus::Waiting => "waiting",
            WoStatus::Completed => "completed",
        }
    }
    pub fn from_key(s: &str) -> WoStatus {
        WoStatus::ALL.into_iter().find(|p| p.key() == s).unwrap_or_default()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkOrder {
    pub id: Id,
    pub title: String,
    pub unit_id: Id,
    #[serde(default)]
    pub priority: Priority,
    #[serde(default)]
    pub status: WoStatus,
    #[serde(default)]
    pub vendor_id: Option<Id>,
    pub opened: NaiveDate,
    #[serde(default)]
    pub closed: Option<NaiveDate>,
    #[serde(default)]
    pub cost: Option<Money>,
    #[serde(default)]
    pub notes: String,
    /// Set for make-ready work created by a move-out.
    #[serde(default)]
    pub turnover: bool,
}

/// An invoice from a vendor, payable from the owner's funds.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bill {
    pub id: Id,
    pub vendor_id: Id,
    pub property_id: Id,
    #[serde(default)]
    pub unit_id: Option<Id>,
    #[serde(default)]
    pub work_order_id: Option<Id>,
    pub date: NaiveDate,
    pub due: NaiveDate,
    pub amount: Money,
    #[serde(default)]
    pub memo: String,
    #[serde(default)]
    pub invoice_no: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillPayment {
    pub id: Id,
    pub bill_id: Id,
    pub date: NaiveDate,
    pub amount: Money,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub bank_account_id: Option<Id>,
    #[serde(default)]
    pub cleared: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerEntryKind {
    /// Owner sends money in (e.g. to cover a large repair).
    Contribution,
    /// Distribution paid to the owner.
    Payout,
    /// Management fee earned by the firm.
    ManagementFee,
    /// Non-cash correction; amount is signed.
    Adjustment,
}

impl OwnerEntryKind {
    pub fn label(self) -> &'static str {
        match self {
            OwnerEntryKind::Contribution => "Owner contribution",
            OwnerEntryKind::Payout => "Owner payout",
            OwnerEntryKind::ManagementFee => "Management fee",
            OwnerEntryKind::Adjustment => "Adjustment",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerEntry {
    pub id: Id,
    pub owner_id: Id,
    pub kind: OwnerEntryKind,
    pub date: NaiveDate,
    /// Positive for contributions, payouts and fees; signed for adjustments.
    pub amount: Money,
    #[serde(default)]
    pub memo: String,
    /// Statement month a management fee covers.
    #[serde(default)]
    pub period: Option<String>,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub bank_account_id: Option<Id>,
    #[serde(default)]
    pub cleared: Option<Id>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankAccount {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub institution: String,
    #[serde(default)]
    pub last4: String,
    #[serde(default)]
    pub opening_balance: Money,
    pub opening_date: NaiveDate,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reconciliation {
    pub id: Id,
    pub bank_account_id: Id,
    pub statement_date: NaiveDate,
    pub statement_balance: Money,
    pub completed_on: NaiveDate,
    #[serde(default)]
    pub cleared_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InspectionKind {
    MoveIn,
    MoveOut,
    Routine,
}

impl InspectionKind {
    pub const ALL: [InspectionKind; 3] = [InspectionKind::MoveIn, InspectionKind::MoveOut, InspectionKind::Routine];
    pub fn label(self) -> &'static str {
        match self {
            InspectionKind::MoveIn => "Move-in",
            InspectionKind::MoveOut => "Move-out",
            InspectionKind::Routine => "Routine",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    #[default]
    Good,
    Fair,
    Damaged,
}

impl Condition {
    pub const ALL: [Condition; 3] = [Condition::Good, Condition::Fair, Condition::Damaged];
    pub fn label(self) -> &'static str {
        match self {
            Condition::Good => "Good",
            Condition::Fair => "Fair",
            Condition::Damaged => "Damaged",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InspectionItem {
    pub area: String,
    pub condition: Condition,
    pub notes: String,
}

pub const INSPECTION_AREAS: [&str; 8] = [
    "Entry & living room",
    "Kitchen & appliances",
    "Bathrooms",
    "Bedrooms",
    "Floors & carpet",
    "Walls, paint & doors",
    "Windows & blinds",
    "Keys & remotes returned",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub id: Id,
    pub unit_id: Id,
    #[serde(default)]
    pub lease_id: Option<Id>,
    pub kind: InspectionKind,
    pub date: NaiveDate,
    #[serde(default)]
    pub items: Vec<InspectionItem>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    Unit,
    Tenant,
    Lease,
    Inspection,
    WorkOrder,
    Bill,
    Property,
    Owner,
}

/// A file copied into the data folder (signed lease, inspection photo, invoice).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: Id,
    pub link: LinkKind,
    pub link_id: Id,
    pub name: String,
    /// Path inside the data folder's `attachments/` directory.
    pub file: String,
    pub added: NaiveDate,
}

impl Attachment {
    pub fn is_image(&self) -> bool {
        let lower = self.file.to_ascii_lowercase();
        [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp"].iter().any(|ext| lower.ends_with(ext))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Deduction {
    pub description: String,
    pub amount: Money,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveOutStatus {
    #[default]
    InProgress,
    Settled,
}

/// The move-out file: inspection, deposit disposition, final statement, turnover.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveOut {
    pub id: Id,
    pub lease_id: Id,
    pub date: NaiveDate,
    #[serde(default)]
    pub notice_date: Option<NaiveDate>,
    #[serde(default)]
    pub forwarding_address: String,
    #[serde(default)]
    pub inspection_id: Option<Id>,
    #[serde(default)]
    pub deductions: Vec<Deduction>,
    #[serde(default)]
    pub status: MoveOutStatus,
    #[serde(default)]
    pub settled_on: Option<NaiveDate>,
    #[serde(default)]
    pub deposit_held: Money,
    #[serde(default)]
    pub deposit_applied: Money,
    #[serde(default)]
    pub refund: Money,
    #[serde(default)]
    pub balance_due: Money,
    #[serde(default)]
    pub refund_payment_id: Option<Id>,
}
