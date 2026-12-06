# NextLease portfolio manager’s guide

Use this guide to open a portfolio, bring over your rent roll, and manage a unit from move-in through turnover. For payment allocation, owner statements, and bank reconciliation, see the [accounting guide](accounting.md). For a move to another computer or a restore, see [data and recovery](data-and-recovery.md).

NextLease 2.0.1 offers a 14-day desktop trial, including when you build the app from its public source. For continued use in your firm, contact Nexttek about an annual binary license from Nexttek Solutions LLC. If you already have a firm key, open **Settings → License** to activate it. [Trial and licensing inquiries](https://nexttek.io) · [Activation instructions](data-and-recovery.md#trial-and-activation)

[First launch](#open-your-portfolio) · [CSV import](#import-a-rent-roll) · [Manual setup](#set-up-and-maintain-a-unit-by-hand) · [Find a record](#find-the-right-file) · [Repairs](#track-repairs-and-inspections) · [Move-out](#move-out-a-resident-and-turn-over-the-unit) · [Reports](#hand-off-reports)

## Open your portfolio

When you open NextLease without an existing portfolio, **Let's set up your firm** offers the following starting points.

| Choose | When to use it | What happens next |
| --- | --- | --- |
| **Create my portfolio** | You will enter the portfolio by hand. | Enter the firm details, then choose **Create portfolio** to open **Properties**. |
| **Import a spreadsheet** | You have a rent roll from another system. | Enter the firm details, then choose **Continue to import**. |
| **Explore the demo** | You want to practice before setting up your firm. | NextLease opens Gem City Property Group, a sample portfolio with 12 units. |
| **Restore a backup** | You already have a NextLease portfolio on another computer. | Select the backup file and follow the restore prompts. |

For either live setup path, enter the **Company name** you want on your documents. Add the **Office address**, **Phone**, and **Email**, and choose the firm’s **Currency**. The defaults are USD, an account named **Operating**, a **Bank balance** of zero, and today for **Balance as of**. Enter the opening balance and date from the bank statement you will reconcile against. Resident balances and deposits are entered separately during import.

### Try a rent payment in the demo

1. Choose **Explore the demo**. In **Overview**, find **Residents who owe** and select **Record payment** beside a resident. The form selects that lease and suggests its balance.
2. Enter a practice payment of $25.00. Confirm the **Resident & lease**, **Date received**, and **Method**. The sample uses one bank account. In a portfolio with several accounts, choose **Deposit to account** as well. Leave **Apply to** set to **Rent & charges** and choose **Record & print receipt**.
3. The numbered receipt opens. Choose **Save PDF…**, **Print**, or **Done**. Open the resident’s row under **Residents** to see the payment and the updated running balance.
4. Open **Unit file** from the resident’s **Lease** card. Select **Work orders** to see repairs at that unit. To return to setup, use **Start my real portfolio** in the sample banner, then **Clear sample & set up**. This clears the sample records and settings, including the practice payment.

**Load sample data** in **Settings** replaces the current portfolio after confirmation. Use the welcome-screen demo before entering live records.

## Import a rent roll

You can also import into an existing portfolio from **Properties → Import spreadsheet**. A portable backup gives you a way back to the pre-import records. See [data and recovery](data-and-recovery.md).

1. On **Import a rent roll**, choose **Download template**, or copy the CSV below into a UTF-8 text file with a `.csv` extension. In Excel or another spreadsheet, export the sheet as CSV.
2. Use one row per unit, including vacant units. **Property** and **Unit** are required on each row. For an occupied unit, add a resident name and a positive monthly rent. Enter lease dates as `YYYY-MM-DD`. A blank lease end means month-to-month. Leave the resident, rent, deposit, and balance columns blank on vacant rows.
3. Set **Go-live month** to the first day of the month you want NextLease to begin billing. It defaults to the first of the current month. Choose **Choose CSV file…**.
4. Compare the preview’s property, unit, and lease counts against the old rent roll. Check **Monthly rent**, **Deposits held**, and **Opening balances** separately. Correct items under **Fix these rows first** in the source CSV and use **Choose another file…** to refresh the preview. Review **Check these** warnings before proceeding.
5. Choose **Post import**. The app opens **Properties**. Open an occupied unit and the resident’s statement to verify the first rent charge, opening balance, and deposit held.

### Example with an occupied and a vacant unit

This sample uses the Birch Court portfolio from the [accounting walkthrough](accounting.md). Copy all three lines, including the header.

```csv
Property,Address,Owner,Unit,Beds,Market rent,Resident,Lease start,Lease end,Rent,Deposit held,Balance owed
Birch Court,10 Birch Ln,Lee Family LLC,1A,2,1400,Dana Cole,2025-06-01,2027-05-31,1350,1350,0
Birch Court,10 Birch Ln,Lee Family LLC,1B,2,1400,,,,,,
```

With an empty portfolio, USD, and **Go-live month** set to `2026-12-01`, the preview should show **1 new property, 2 units, 1 lease, and 1 new owner**. Monthly rent is **$1,350.00**, deposits held total **$1,350.00**, and opening balances total **$0.00**. Unit 1B is vacant. For the same bank figures as the walkthrough, use a **Bank balance** of **$5,000.00** as of **November 30, 2026** during setup.

**What goes into the opening balance?** Enter the amount the resident owed immediately before the go-live month. A negative opening balance carries a resident credit. In the sample, Dana’s opening balance is zero. Posting the import during December adds December rent, giving her a $1,350.00 balance. If she had also owed $200.50 through November 30, an opening balance of $200.50 would bring the December balance to $1,550.50 before new payments. Including December rent in the CSV balance would count it twice.

**What happens to deposits and earlier rent?** The importer records a positive deposit as both a deposit charge and a matching amount already held. It creates no new bank receipt for that money. Rent posts from the later of the go-live month or the lease-start month through the current month, stopping at the lease end if earlier. A missing start date triggers a warning and uses the go-live month as the start when posted. NextLease matches properties by name and units by label within a property, ignoring case. A repeated unit in the same file or a lease overlapping one already recorded blocks posting.

## Set up and maintain a unit by hand

1. In **Properties**, select **Add property**. Enter its name, address, and type. Select an existing **Owner**, or link one later. On **Owners → Add owner**, **Link a property now** can link an existing property. A linked property contributes to that owner’s statement.
2. Select **Add unit** on the property. Enter **Unit # / name**, beds, baths, square feet, and market rent. Each unit label must be unique within that property.
3. Select **Lease it** for the vacant unit, or **Residents → New lease**. Pick an existing resident or **+ New resident**. Add the household, check the start and end, and enter the agreed amounts. The form starts with today’s date, a one-year term, and the unit’s market rent for both monthly rent and security deposit. Clear **Lease end** for month-to-month.
4. Choose **Create lease**. The resident file opens. Check the statement for rent and the deposit charge. For a mid-month start, first-month rent is prorated by days. To record deposit money when received, use **Record payment** and set **Apply to** to **Security deposit**. Manually entering a historical lease can post rent from its original start. Use the import’s go-live month when carrying over an existing rent roll.
5. In the resident file, use **Edit** for contact details and **Edit lease** for the term, household, or monthly rent. The top **Attach file** links a document to the resident. Use **Attach file** in the **Documents** card to link a signed agreement to the current lease. In the unit file, use **Attach file** for records such as an appliance manual.

On a vacant unit’s file, use **Ready to rent**, **Make-ready**, or **Off market** to record its availability. The **Make-ready** filter on **Properties** brings the units needing turnover work into one list.

Review firm-wide rent rules under **Settings**. The starting values are due day **1**, a **5-day** grace period, a flat late fee of **50** in the firm currency, an **8%** default management fee, and a **3%** default renewal increase.

To renew, open **Residents → Ending ≤ 60d** and select the resident. Choose **Renew** in the lease card. Check the unit’s upcoming leases for a date conflict. **Renew lease** replaces the end date and rent immediately. Existing rent charges keep their amounts, but the next unposted month uses the new rate. If an increase starts after the current term, post the final old-rate month before recording that increase.

## Find the right file

Use the **All properties** menu in the header to narrow **Overview**, **Properties**, **Residents**, and **Maintenance** to one building. Choose **All properties** again to clear it. On **Residents**, search a name, unit, email, or phone. Switch from **Active** to **Past**, **Upcoming**, or **All** to find a household outside its current term. **Owing** lists lease balances above zero.

Global search finds residents, units, properties, vendors, owners, and work orders. Enter part of a name or an issue, use the arrow keys to highlight a result, and press Enter. Choosing a property sets the property filter. Choosing a work order opens it for editing.

| Action | macOS | Windows / Linux |
| --- | --- | --- |
| Open global search | ⌘K | Ctrl+K |
| Record a payment | ⌘R | Ctrl+R |
| Open Settings | ⌘, | Ctrl+, |
| Back | ⌘[ | Alt+Left |
| Dismiss search, menu, or dialog | Esc | Esc |

## Track repairs and inspections

- **Log a repair.** Open the unit file and choose **Work order**, or choose **Maintenance → New work order**. Describe the **Issue**, confirm the unit, priority, and opened date, and assign a vendor if known. New orders default to **Open** and normal priority. Choose **Create work order**. Select its row in **Maintenance** to update its status or notes.
- **Finish the job.** Choose **Complete**, enter **Final cost** and **Completed on**, and review **Vendor invoice**. With a positive cost and an assigned vendor, **Create an unpaid bill for this cost** sends the bill to **Vendors & bills**. Choose **No bill (already paid or no charge)** when appropriate, then **Mark complete**. A new bill still needs a payment entry when you pay it. See the [accounting guide](accounting.md).
- **Record a routine inspection.** Open a unit and choose **Inspection**. The checklist starts with eight areas marked **Good**. For each area, verify **Good**, **Fair**, or **Damaged** and add notes where needed. Set the date, use **Add photos…** for supporting images, then choose **Save inspection**. Reopen the unit’s **Inspections** tab to review or edit the record.

## Move out a resident and turn over the unit

Open the resident’s lease and choose **Start move-out**. You can return to the same record through **Move-out file**.

1. **Notice & date.** Confirm the move-out date, enter the notice date and forwarding address if known, then choose **Save & continue**.
2. **Inspection.** Choose **Start move-out inspection**. Record conditions and photos and save. Choose **Continue to deposit**, or **Skip inspection** to proceed without a checklist.
3. **Deposit & deductions.** Add each deduction with its type, description, and amount using **Add deduction**. Review the deposit held and the projected refund or balance due. Choose **Continue to final statement**.
4. **Final statement.** Verify the amount and refund method. **Settle account** or **Settle & refund** opens a confirmation. **Settle** posts the final ledger entries and locks the settlement. If a refund is due, issue it through your normal payment method. Use **Deposit statement PDF…** or **Print** for the resident’s copy.
5. **Turnover.** Choose **Continue to turnover**. Use **Add task** for cleaning, repairs, or rekeying, and **Complete** as each job finishes. Completing the last open turnover task for a vacant unit marks it **Ready to rent**. If the work is already done, use **Mark ready to rent**. Choose **Create next lease** when the next resident is ready.

## Hand off reports

In **Reports**, choose **CSV** on the export you need. The report cards export the whole portfolio, including when the header shows a single property. Check the file’s contents before sharing.

| For | Export or document |
| --- | --- |
| Leasing review | **Rent roll** covers every unit. **Lease expirations** covers active leases ending within 120 days. |
| Collections follow-up | **Delinquency** lists positive lease balances, largest first. A resident’s own statement is available from their file. |
| Maintenance handoff | **Work order log** includes issue, unit, vendor, status, and cost. |
| Bookkeeping | **All transactions** covers resident charges, payments, and refunds. **Deposits held** separates amounts required and held. **Vendor payments** summarizes the current year’s payments. |
| Owner review | **Income by property** covers six months of collections. For the firm-branded monthly statement, open the owner under **Owners** and select the statement month. |

For the month-end sequence, see the [accounting guide](accounting.md). For trial access and commercial terms, see [NextLease licensing](../README.md#trial-and-commercial-licensing).
