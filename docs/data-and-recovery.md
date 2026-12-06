# Data, backups and recovery

To move NextLease to another computer, make a portable backup on the original computer and choose **Restore a backup** on the new computer’s welcome screen. If the current portfolio fails to open, first keep a copy of its entire data folder. Choose a backup from before the problem began.

## Locate the portfolio

In an open portfolio, **Settings → Data & backups → Open data folder** opens the active folder. **File → Open Data Folder** also works at the welcome screen.

| System | Default folder |
| --- | --- |
| macOS | `~/Library/Application Support/NextLease/` |
| Windows | `%APPDATA%\NextLease\` |
| Linux | `$XDG_CONFIG_HOME/NextLease/` when configured, otherwise `~/.config/NextLease/` |

`NEXTLEASE_DATA_DIR` overrides this location for the running application. The value is the portfolio folder itself. If NextLease unexpectedly shows the welcome screen, check the active folder and operating-system user before creating a portfolio.

| Item in the data folder | Contents |
| --- | --- |
| `nextlease-data.json` | Portfolio records, firm settings, and links to attachments. NextLease saves changes through a temporary file and a rename. |
| `attachments/` | Copies of uploaded files, including signed leases and inspection photos. Keep the stored filenames so the records can open them. |
| `documents/` | PDFs generated for printing, such as receipts and statements. Copy this folder separately to retain the exact PDFs previously issued. |
| `auto-backups/` | Dated snapshots of the portfolio records. |
| `license.json` | Local activation and trial state. Keep your issued license key available for a move. |

## Make a backup

**Automatic snapshots** use the filename `nextlease-YYYY-MM-DD.json`. NextLease checks at startup when a data file exists and after a normal saved edit if that date still needs a snapshot. It keeps up to 30 JSON snapshots. More edits on the same day leave the first snapshot in place. The status bar shows the snapshot date when one is available. To recover attachments from a snapshot, you also need the corresponding files from `attachments/`.

**Portable backups** are the best choice for transferring a portfolio or recovering from a failed drive.

1. Open **Settings → Data & backups → Back up now…**, or **File → Back Up Data…**.
2. Pick a destination you can access if this computer fails. The suggested filename is `nextlease-backup-YYYY-MM-DD.nextlease`. Keep older copies under distinct names when you need more than one per day.
3. Wait for **Backup saved**. The export contains the current records and the readable files linked to them. A missing or unreadable attachment is silently skipped. Open important signed leases or photos before exporting and again after restoring.

Portable files contain readable portfolio data and encoded copies of the attachments. Store them where only the intended people can access them. A portable export omits generated PDFs, automatic backup history and activation state. To preserve all three, quit NextLease and copy the entire data folder as well.

## Restore a portfolio

1. **Preserve the current portfolio.** Restore replaces its records. If it opens, make a separate portable backup. If it fails to open, locate the data folder, quit the app, and copy that folder to another location. Then reopen NextLease.
2. In an open portfolio choose **Settings → Data & backups → Restore from backup…**. On the welcome screen choose **Restore a backup** below the setup options.
3. Select **Choose file…** and open a portable `.nextlease` or older `.keystone` backup. You can also select a dated automatic JSON snapshot or a compatible NextLease or Keystone data file.
4. Wait for **Backup restored** and the Overview screen. Check the firm name, the most recent expected payment and its resident balance. Open a linked document or inspection photo. On a running trial or licensed installation, NextLease posts outstanding scheduled rent through the current period after restore. A historical backup can therefore show newer rent charges.

Embedded files are written into `attachments/`. A records-only restore can open existing attachments if the matching stored files are present. For a move, activate the destination installation with the firm’s key if needed.

When replacing an existing database, NextLease attempts to copy it to `nextlease-data.json.before-restore`. A later restore can replace this copy. To undo a restore, first copy that file to a separate location. Select your pre-restore portable backup or the saved copy of the records. For the latter, recover any missing files separately into `attachments/` under their original stored names.

## Move from Keystone PM

When using the default location, NextLease looks beside its own folder for `Keystone PM/keystone-data.json`. If there is no current NextLease data file, it copies the old records, available attachment files, automatic backups and local license state. The original Keystone PM folder remains available. Copy any old `documents/` PDFs you want to keep separately.

Keystone Electron v1 records convert to the current schema, with money stored in cents. Review opening balances, historical payment allocations and the new operating account. In particular, v1 payments whose memo is exactly “Deposit” (case-insensitive) are assigned to deposits. Other v1 payments are assigned to rent. If you already have a NextLease portfolio, or use `NEXTLEASE_DATA_DIR`, use the restore steps above to bring in a Keystone file.

## Trial and activation

The NextLease 2.0.1 desktop trial starts on first launch and lasts 14 days. Nexttek Solutions LLC licenses the desktop binary annually per firm for its own operations. The same terms cover a local build from the public source. Contact Nexttek about the trial or a commercial license. [Contact Nexttek](https://nexttek.io) · [Current license terms](../LICENSE)

To activate a trial or expired installation, open **Settings → License**, paste the complete key, and select **Activate**. NextLease verifies the key offline. It accepts current `NXL-` keys and valid `KPM-` keys issued for Keystone PM. Settings displays the licensed firm, plan, seats and expiration. Use **View license terms** on this card or **Help → Software License…** to read the agreement offline.

After the trial or a dated license expires, ordinary edits and automatic rent posting stop. You can still open records, print documents, export reports, and back up or restore a portfolio. Restoring a portable backup uses the destination installation’s license state.

## Troubleshooting

| Symptom | What to do |
| --- | --- |
| NextLease reports a data read error and opens the welcome screen | Preserve the entire folder. Choose **Restore a backup** directly. Creating a portfolio or loading the demo can overwrite the file you need to recover. A snapshot taken on the day of the failure may contain the same damage, so try an earlier copy. |
| “Not a NextLease or Keystone backup file” or “A file in the backup is damaged” | Select the original backup or a different dated copy. CSV reports and PDF statements are for sharing or printing. For a rent-roll CSV, use **Import a spreadsheet**. |
| A restored record says its file is missing | Recover the matching stored file from the old `attachments/` folder, or restore a portable copy that contains it. Look in `documents/` for a previously printed PDF and in `attachments/` for an uploaded signed lease. |
| An edit or backup reports a write error | Check free space and write access to the active data folder or selected backup destination. Retry the failed operation and confirm it saved. |
| A license key fails verification | Check the full key against the one issued to your firm and confirm the computer’s date. If it still fails, use **Help → Nexttek Support** and provide the error message. |
| A portfolio was erased using **Erase all data** | Check for a portable backup, dated snapshots or `nextlease-data.json.before-erase`. The erase operation removes the active records, attempts a pre-erase copy, and leaves the attachment files, generated documents, snapshots and license state in the folder. |

For daily workflows, see the [user guide](user-guide.md). For commercial use beyond operating the desktop app and for the historical 2.0.0 license, see [NextLease licensing](../README.md#trial-and-commercial-licensing).
