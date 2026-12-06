<h1 align="center">
  <img src="docs/images/nextlease-header-dark.svg" width="100%" alt="NextLease">
</h1>

<p align="center">
  <strong>Offline property management for independent firms.</strong><br>
  Track rent, coordinate repairs, and close the month on your own computer.
</p>

<p align="center">
  <a href="#trial-and-commercial-licensing"><img src="https://img.shields.io/badge/version-2.0.1-5965d9" alt="Version 2.0.1"></a>
  <a href="#get-started"><img src="https://img.shields.io/badge/trial-14_days-b45c31" alt="14-day trial"></a>
  <a href="docs/data-and-recovery.md"><img src="https://img.shields.io/badge/storage-local-287b70" alt="Local data storage"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Proprietary-586171" alt="Proprietary license"></a>
</p>

<p align="center">
  <a href="#why-nextlease">Why NextLease</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="docs/user-guide.md">User guide</a> ·
  <a href="#trial-and-commercial-licensing">Licensing</a>
</p>

## Why NextLease

NextLease keeps a unit’s lease, resident ledger, inspections, and work orders together. When an owner asks about a repair on their statement, you can trace the charge back to the vendor bill and its payment in the bank register. Built by Fidele Kirezi Cyisa at Nexttek Solutions LLC in Rust with GPUI, the app stores the portfolio on your computer. [Accounting and month-end](docs/accounting.md) · [Backups and recovery](docs/data-and-recovery.md)

## Screenshots

![NextLease Overview in dark mode with the macOS window controls, rent collections, expiring leases, and open work orders](docs/images/nextlease-overview-macos-dark.png)

The sample portfolio has 10 of 12 units leased, $8,820 collected this month, and four open work orders. Choose **Open sample portfolio** on first launch to explore these screens.

## Get started

You can inspect the public source and build the app locally for a **14-day evaluation**. The trial starts when you first launch the desktop app. With Rust 1.100 or later and the native build tools installed, run the following from the project root. [Build prerequisites](docs/development.md#build-environment) · [Trial and licensing inquiries](https://nexttek.io)

```sh
cargo run --locked --bin nextlease
```

On first launch, choose **Open sample portfolio** to explore 12 units across three properties. Try **Overview → Residents who owe → Record payment** and open the resulting receipt. **Start my real portfolio** clears the sample and returns to setup. To begin with your own records immediately, choose **Create portfolio** or **Import rent roll** on the welcome screen. [Portfolio manager’s guide](docs/user-guide.md)

## What you can do

| Workflow | What you can finish in NextLease |
| --- | --- |
| Set up a portfolio | Import a CSV rent roll, preview units and balances, and choose the first month to bill. Or enter a property, its units, and their leases by hand. [Try the sample CSV](docs/user-guide.md#example-with-an-occupied-and-a-vacant-unit) |
| Manage a tenancy | Record payments, issue numbered receipts, review the resident’s statement, and keep the signed lease with the unit or resident file. [Record rent or a deposit](docs/accounting.md#record-rent-deposits-and-credits) |
| Handle repairs and turnover | Assign a work order, turn completed work into a vendor bill, document a move-out inspection, settle the deposit, and mark the unit ready for its next resident. [Move-out walkthrough](docs/user-guide.md#move-out-a-resident-and-turn-over-the-unit) |
| Close an owner’s month | Match posted transactions to a bank statement, account for fees and reserves, record a payout, and print the monthly owner statement. [Worked month-end example](docs/accounting.md#worked-month-end-example) |
| Hand off or recover records | Export reports as CSV and statements as PDF. Use a portable `.nextlease` backup to move records and attached files to another computer. [Restore a portfolio](docs/data-and-recovery.md#restore-a-portfolio) |

NextLease is designed for **one operator per installation** with one portfolio currency. Payments and payouts are recorded after money moves through your usual payment channel. The desktop app has no shared live database or resident payment portal.

## Trial and commercial licensing

**NextLease 2.0.1 is proprietary software licensed by Nexttek Solutions LLC.** After the 14-day evaluation, a firm can obtain an annual license to use the desktop binary for its own operations, including a copy it builds from the public source. Firm activation keys are verified offline. [Current license terms](LICENSE) · [How to activate](docs/data-and-recovery.md#trial-and-activation)

Commercial use of the source beyond those permissions, embedding NextLease in another product, redistribution, resale, and white-label use require a separate written agreement with Nexttek Solutions LLC. [Commercial licensing inquiries](https://nexttek.io)

NextLease **2.0.0** was published under the MIT License. The MIT grant continues to apply to the code and documentation released at that revision. [Historical public revision](https://github.com/itfidele/nextlease/tree/a9b3162d7ec1eef196b10ab094c36b37c63e7bc0) · [Preserved 2.0.0 license](licenses/NextLease-2.0.0-MIT.txt)

## Support

In the app, choose **Help → Nexttek Support**. For a bug report, include your operating system, NextLease version, and steps to reproduce it using the sample portfolio. [Contact Nexttek](https://nexttek.io)

Copyright © 2026 Nexttek Solutions LLC. Third-party crates and bundled icons retain their respective licenses.
