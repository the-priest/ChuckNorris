---
name: bookkeeping
description: "Keep the books of a small business or club: sort receipts, record income and costs, bank matching, VAT, month end, plain accounting. Use for receipts, ledgers and getting papers ready for the accountant."
license: MIT
metadata:
  title: Bookkeeping for the small
  group: work
  credit: Chuck
  when: "bookkeeping/bookkeeper/=accounting/double entry/ledger cli/hledger/beancount/gnucash/profit and loss/balance sheet/cash flow/bank reconciliation/chart of accounts, receipts/bank statements/expenses + sort/scan/categorize/categorise/business/record/accountant/folder/for the company, bank statement/bank statements + receipts/invoices/match/reconcile"
---

# Books in order

(Private money: ```skill household-money```. The tax return: ```skill taxes```. Writing an invoice: ```skill invoice```.)

Which country, which form (sole trader, company, club), does it pay VAT, who files it? Many small ones may simply write down **income minus costs**; a company needs double entry. If in doubt: ask the accountant how they want it, before 300 receipts are sorted wrongly.

## Once

- **A bank account only for it.** Saves more than any program.
- Folder `2027/01/`, file `2027-01-14_hetzner_24.90_hosting.pdf`. Paper: photograph it at once (thermal paper fades), keep the original where the law wants it.
- List of kinds, at most 20: sales, goods, rent, phone, travel, tools, fees, advertising… the accountant's, if there is one.

## Each week, half an hour

1. Receipts in. Read the PDFs: date, seller, number, net, VAT, total. Check that **net + VAT = total**, and mark what couldn't be read instead of guessing it.
2. Bank statement as CSV beside it: every line gets a receipt or a question. Amount and date ± 5 days, then the name.
3. What's open: who owes, since when? Reminder after a week: ```skill email-reply```.

A table with *date, receipt, who, what for, kind, net, VAT %, VAT, total, paid on, by* is enough (```skill spreadsheets```). As text that git keeps: `hledger`, `beancount`:

```
2027-01-14 Hetzner  hosting
    expenses:hosting      20.92 EUR
    assets:vat             3.98 EUR
    assets:bank          -24.90 EUR
```

## Month end

- [ ] Bank balance in the books = on the statement, **to the cent**. A difference is looked for, not "corrected". Divisible by 9: digits swapped.
- [ ] Each payment has a receipt; list of the missing ones with date and amount.
- [ ] VAT: taken in minus paid; who has to be charged without it (abroad)? Date in the diary.
- [ ] Put tax aside: a quarter to a third of the profit onto a second account.
- [ ] Three numbers for the owner: came in, went out, lasts for how many months.

Mixed things (phone, car, study at home): a share with a reason, always the same. Large things are spread over years.

A receipt is never changed or made up; a mistake is put right by a second entry. Kept 7 to 10 years, twice. Rules and limits change every year: ```search``` for this year's, official page. What is unsure goes on a list for the accountant.
