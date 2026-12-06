# Accounting in NextLease

Use **Ledger** for amounts residents owe, **Owners** for money available to distribute, and **Banking** to match cash movements to a bank statement. A security deposit touches all three. It reduces the resident’s balance when collected, enters the bank register, and stays separate from owner income while held.

[Resident ledger](#record-rent-deposits-and-credits) · [Vendor bills](#enter-and-pay-a-vendor-bill) · [Owner statements](#close-an-owners-month) · [Bank reconciliation](#reconcile-a-bank-account) · [Worked example](#worked-month-end-example) · [Exports](#choose-an-export)

## Record rent, deposits and credits

1. Open **Ledger → Resident statements** and select the lease. Check the resident and unit. **Balance** is the total of all charges less all payments on that lease. **Deposit held** is the amount received as a security deposit, less amounts applied at move-out.
2. Choose **Record payment**. Enter the amount actually received, date, method and reference. **Apply to** defaults to **Rent & charges**. Choose **Security deposit** for deposit money. If a check covers both, enter the two portions separately with the same check number. Each entry gets its own receipt. If the portfolio has multiple bank accounts, select **Deposit to account** for each entry.
3. Choose **Record & print receipt**. In **Receipt ready**, use **Print** or **Save PDF…**. Reopen a numbered receipt with the printer icon beside its payment. These actions record money already received through the selected method.
4. For utilities, damages, fees or a concession, select **Charge**. Enter the date, amount and description, then **Add to ledger**. Use **Credit / concession (reduces balance)** to waive an amount. A positive value entered for this type becomes a negative charge. Removing an automatic rent charge allows it to post again.

Rent posts monthly through the current month or the lease’s end month, whichever is earlier. The first month counts days from the lease start through month-end, inclusive. An imported lease bills from the go-live month if that is later than its start month. A **Deposit held** imported with the rent roll is an opening amount already received. It appears on the lease without creating another bank deposit.

**Assess late fees** uses the firm’s settings and applies to all qualifying active leases. The defaults are rent due on the 1st, five grace days and a flat $50 fee in a USD portfolio. With those settings the first eligible day is the 7th. NextLease checks the **whole lease balance**, so an unpaid deposit or another charge can qualify even when rent is current. Review individual statements before confirming the batch. The batch skips a lease with a late fee already posted for that month.

At move-out, open the resident’s **Move-out** workflow. Save the move-out date, record the inspection and deductions, and review **Deposit disposition**. Settlement posts the deductions, applies the held deposit against the balance, then records any refund or shows the amount still owed. A refund goes into the default bank register. Use **Deposit statement PDF…** for the resident’s copy and issue any money due through your usual payment method.

## Enter and pay a vendor bill

In **Vendors & bills → New bill**, select the vendor and the property that bears the expense. Enter the description, invoice number, amount, bill date and due date. The form initially proposes a due date 30 days after the bill date. Completing a maintenance order can also create an unpaid bill for its final cost. Look in **Bills** for that invoice before entering it again.

When the vendor receives a payment, open **Bills → Pay**. The suggested amount is the balance remaining. Enter the amount actually paid, payment date, method and reference. Select **Paid from account** if shown, then choose **Record payment**. A partial payment leaves the rest open. Any unpaid remainder after the due date shows as overdue. The bank withdrawal, the owner’s expense and the vendor’s **Paid YTD** use the actual payment date and amount.

## Close an owner’s month

1. In **Owners**, confirm the owner’s linked properties, fee rate and **Operating reserve**. Use **Properties** to assign an unlinked property. Its collections and paid bills appear on the statement of its linked owner. A blank **Management fee %** uses the firm’s default, initially 8%.
2. Open **Statements** and choose the month. Check **Opening balance**, resident income received, vendor expenses paid, contributions and previous payouts. Use **Contribution** to record money the owner put into the account. Deposits held are shown separately. The deposit figure is the amount currently held across the owner’s leases, including when you view an earlier month.
3. Under **Close the month**, choose **Post fee**. The app applies the fee percentage to **Income collected** before expenses and deducts any fee already posted for that month. Posting reduces the owner balance and creates a withdrawal in the default bank register. Verify the corresponding transfer against your bank.
4. Check **Available for distribution** after posting the fee. It is the closing owner balance less the reserve, floored at zero. Select **Record payout** for the actual distribution, check its date and bank account, and record the amount paid.
5. Select **Print**, **PDF…** or **CSV…** on the owner statement. The PDF includes the reserve and amount available. The CSV contains opening balance, dated activity and closing balance.

## Reconcile a bank account

Start with the prior statement’s closing balance and date in **Banking → Add account**. The register combines cash receipts, refunds, vendor payments, management fees, owner contributions and payouts assigned to the account. The opening balance belongs to the account as a whole. Each owner has a separate balance based on that owner’s recorded activity.

1. Select the account in **Banking** and choose **Reconcile**. Enter **Statement ending date** and **Statement ending balance** from the bank.
2. Match each posted bank transaction with entries under **Deposits & credits** and **Payments & debits**. A bank deposit can cover several resident receipts. Tick each component once. Leave outstanding checks or deposits in transit unchecked.
3. If the difference persists, check the account, dates, split receipts and uncleared checks. NextLease calculates cleared balance as beginning cleared balance plus the selected deposits less the selected payments. **Finish reconciliation** becomes available at a zero difference with a valid date.
4. Retrieve the PDF from the printer icon under **Reconciliations**. Use **Export CSV** on the register for transaction amounts, running balances and cleared status. To correct an item already reconciled, use **Undo reconciliation** on the latest reconciliation for that account and match its items again.

## Worked month-end example

Birch Court is owned by Lee Family LLC. The Operating account opens at **$5,000.00 on November 30, 2026**. A December 1 rent-roll import carries forward Dana Cole’s $1,350 security deposit in unit 1A. The owner starts December with a zero balance and zero reserve. The example uses the 8% default fee.

| December entry | What to record | Effect on Operating |
| --- | --- | ---: |
| 2nd · Dana, 1A | $1,350.00 ACH, **Rent & charges** | +$1,350.00 |
| 10th · Ace Plumbing | Pay $325.00 by check 2001 against Birch Court invoice A-77, dated December 5 | −$325.00 |
| 15th · Eli Park, 1B | $1,400.00 check 1001, **Security deposit** | +$1,400.00 |
| 15th · Eli, 1B | $767.74 check 1002, **Rent & charges**. The lease started December 15 at $1,400 per month, so December rent covers 17 of 31 days. | +$767.74 |

If these four movements have cleared, the bank statement ends at **$8,192.74**. Select all four to reconcile to zero difference. Dana’s carried-forward deposit is already reflected in the opening position.

The owner’s December income is **$2,117.74**. Subtract the plumbing payment of **$325.00** and the 8% fee of **$169.42**. That leaves **$1,623.32 available**. Record a payout of $1,623.32 to bring the owner’s closing balance to $0.00. The two residents still have **$2,750.00** in deposits held. If the fee and payout clear on the next bank statement, leave them outstanding until that reconciliation. [Worked scenario in the acceptance test](../tests/acceptance.rs)

## Choose an export

| What you need | Where to find it |
| --- | --- |
| One resident’s running balance | **Ledger → Resident statements**. Use **Print statement** or **Export CSV**. |
| Resident charges, payments and refunds across the portfolio | **Reports → All transactions → CSV**. Use the bank register for vendor and owner cash movements. |
| Deposit holdings or residents with balances | **Reports → Deposits held** or **Delinquency**. Delinquency lists positive lease balances, without aging them by due date. |
| Vendor totals for the current year | **Reports → Vendor payments**. The export totals payments by vendor. |
| Property collections over the last six months | **Reports → Income by property**. The on-screen **Repairs** column uses closed work-order costs. The owner statement uses vendor bills actually paid. |
| An owner’s monthly activity or a cleared bank statement | **Owners → Statements → PDF… / CSV…** or **Banking → Reconciliations → Reconciliation report**. |

For first-time setup and daily operations, see the [User guide](user-guide.md). For backup, restore and attachment storage, see [Data and recovery](data-and-recovery.md). [Project overview](../README.md)
