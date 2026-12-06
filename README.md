# NextLease

NextLease is an offline desktop app for property managers who collect rent, pay vendors, and report to owners. It keeps each unit’s lease, resident ledger, inspections, and work orders together. At month-end, you can trace a rent receipt or repair bill through the bank register to the owner’s statement.

Built by Nexttek Intelligence LLC in Rust with GPUI. The portfolio lives on your computer. The source is available under the [MIT License](LICENSE).

[Run from source](#run-from-source) · [User guide](docs/user-guide.md) · [Accounting and month-end](docs/accounting.md) · [Backups and recovery](docs/data-and-recovery.md)

![NextLease in dark mode on macOS, showing the window controls, rent collections, expiring leases, and open work orders for the 12-unit sample portfolio](docs/images/overview.png)

## Run from source

1. Download or clone the source and open a terminal in the folder containing `Cargo.toml`.
2. Install Rust **1.100 or later** with Cargo and the native build tools for your operating system. On macOS, install the Xcode command-line tools. [Rust installation](https://rust-lang.org/tools/install/) · [Platform build notes](docs/development.md#build-environment)
3. Start the desktop app.

   ```sh
   cargo run --locked --bin nextlease
   ```

The first build downloads and compiles dependencies. On a fresh installation, choose **Open sample portfolio** to explore 12 units across three properties. Try **Overview → Residents who owe → Record payment** and open the resulting receipt. When you’re ready, **Start my real portfolio** clears the sample and returns to setup. To begin with your own records immediately, choose **Create portfolio** or **Import rent roll** on the welcome screen.

## What you can do

| Workflow | What you can finish in NextLease |
| --- | --- |
| Set up a portfolio | Import a CSV rent roll, preview units and balances, and choose the first month to bill. Or enter a property, its units, and their leases by hand. [Try the sample CSV](docs/user-guide.md#example-with-an-occupied-and-a-vacant-unit) |
| Manage a tenancy | Record payments, issue numbered receipts, review the resident’s statement, and keep the signed lease with the unit or resident file. [Record rent or a deposit](docs/accounting.md#record-rent-deposits-and-credits) |
| Handle repairs and turnover | Assign a work order, turn completed work into a vendor bill, document a move-out inspection, settle the deposit, and mark the unit ready for its next resident. [Move-out walkthrough](docs/user-guide.md#move-out-a-resident-and-turn-over-the-unit) |
| Close an owner’s month | Match posted transactions to a bank statement, account for fees and reserves, record a payout, and print the monthly owner statement. [Worked month-end example](docs/accounting.md#worked-month-end-example) |
| Hand off or recover records | Export reports as CSV and statements as PDF. Use a portable `.nextlease` backup to move records and attached files to another computer. [Restore a portfolio](docs/data-and-recovery.md#restore-a-portfolio) |

NextLease is designed for **one operator per installation** with one portfolio currency. Payments and payouts are recorded after money moves through your usual payment channel. The desktop app has no shared live database or resident payment portal.

## Contributing

Run the test suite from the project root.

```sh
cargo test --locked
```

The acceptance test follows one portfolio from spreadsheet import to owner statement, then restores its records and a signed lease on a second installation. For a change to calculations or saved data, include a small example that shows the expected result. For a UI change, use the sample portfolio when sharing screenshots. [Acceptance test](tests/acceptance.rs) · [Contributor guide and code map](docs/development.md)

## License and desktop activation

The MIT license covers this source and its documentation. The desktop application as built includes a **14-day trial** and verifies firm activation keys offline. When the trial ends, saved records remain available to view, export, and back up. Valid Keystone PM keys also work in NextLease. [License text](LICENSE) · [Trial and activation](docs/data-and-recovery.md#trial-and-activation)

Copyright © 2026 Fidele Kirezi Cyisa. Third-party crates and bundled icons retain their respective licenses.
