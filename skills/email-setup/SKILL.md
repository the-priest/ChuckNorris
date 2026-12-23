---
name: email-setup
description: Set up a mail account in Thunderbird or another program, move mails between providers, and get spam under control. Use when mail can't be sent, fetched or found, or the inbox drowns.
license: MIT
metadata:
  title: Mail programs and spam
  group: computer
  credit: Chuck
  hint: Thunderbird, moving mail, spam
  when: thunderbird/evolution/kmail/outlook/geary/mail program/email program + set up/gmail/account/cant send/@broken/configure/add/password/calendar/sync/sent, gmail/outlook/gmx/icloud/yahoo/imap/smtp + in thunderbird/set up/password/server settings/@broken, spam + so much/do something/less/too much/stop/filter/inbox/get rid/newsletters, move/transfer + mails/emails/mailbox + to/new provider/from, inbox + full/thousands/overflowing/clean/zero, unsubscribe + newsletters/from all, mail/email/gmail/outlook/mailbox/account + thunderbird/geary/evolution/kmail
---

# Mail

## Set it up

Thunderbird finds nearly every provider by itself: name, address, password. They type the password. When it doesn't:

- **IMAP, not POP3**, so that the mails stay on the server and on every device.
- Gmail, Outlook.com, Yahoo: sign in through the browser window (OAuth2). iCloud, and others with two-factor: an **app password** from their security settings; the normal one is refused.
- GMX, Web.de and others: IMAP has to be switched on once in the web mail.
- Settings are on the provider's help page (```fetch``` it): port 993 for IMAP, 465 or 587 for sending, always encrypted.
- Company accounts: Exchange support came to Thunderbird only lately; Evolution with `evolution-ews` is the tried one. Some firms allow only their own app.

## Can't send, but receives

It's the outgoing server (SMTP), which has its own user, password and login method: Account Settings › Outgoing Server. Port 25 is closed at home: 587 or 465. "Relay denied", "sender not allowed": the From address doesn't belong to that login. The error console (Ctrl+Shift+J) and the exact words help the ```search```.

A copy in Sent twice, or never: Account Settings › Copies & Folders. Search finds nothing, folders empty: right click › Properties › Repair Folder.

## To another provider

1. Both accounts in Thunderbird, by IMAP. Create folders, copy (don't move) in portions of a few thousand; or `imapsync` for big ones.
2. Compare the numbers per folder.
3. Forwarding on at the old one, tell people, change the address at bank, authorities, shops, and every account that resets its password by mail. That list is the real work: ```mail welcome OR registration``` shows where they have accounts.
4. Keep the old one a year. Then delete.

Archive on your own disk: `Local Folders`, or export as mbox/eml. Backup is the profile folder, with Thunderbird closed.

## Spam

- **Legal newsletters**: unsubscribe (link at the bottom, or List-Unsubscribe). ```mail unsubscribe | past month``` shows who sends most. Offer the list, they tick.
- **Real spam**: never answer, never "unsubscribe" there: it proves the address lives. Mark as junk, so the filter learns: at the provider's web mail most of all. Pictures from outside stay off.
- Rules for what remains: by sender or list into folders, only people in the inbox.
- It got sudden and massive? Somebody may hide a real mail in the flood (an order, a password reset). Search for those first.
- An address that is burnt: aliases from now on (```skill privacy```).
- Mails that seem to come from themselves: forged senders, mostly harmless. Check sent mail and signed-in devices; if something is there, ```skill pc-security```.

Done when a mail to themselves went out **and** came back, and an attachment opens.
