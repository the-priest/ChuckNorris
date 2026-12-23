---
name: passwords
description: "Get passwords in order: a password manager, moving out of the browser, two-factor codes, passkeys, and what to do after a leak. Use for anything about accounts, passwords or 2FA."
license: MIT
metadata:
  title: Passwords and sign-in
  group: computer
  credit: Chuck
  hint: password manager, two-factor, leaks
  when: password/passwords + in order/which/should i use/leak/leaked/safe/organize/organise/reuse/same/strong/export/import/store my/forgot/family/remember all, two factor/two-factor/2fa/authenticator/passkey/passkeys/yubikey + set up/how/which/for/lost/move/new phone/turn on, account/accounts + leak/leaked/breach/stolen/in order/secure my, password manager + @get/import/switch/export/which, bitwarden/keepass/keepassxc/1password/lastpass
---

# Passwords

**You never want to see one.** They type passwords themselves, into the page or into ```secret```. Never write one into a chat, a file, a command or a note, and don't ask for it. If they paste one here, tell them to change it.

## The plan, in the order that helps most

1. **A password manager**, so that every account can have its own long password:
   - **Bitwarden**: on every device by itself, free, open. The right one for most people. (Vaultwarden is the server for one's own machine.)
   - **KeePassXC**: one encrypted file on your own disk, no cloud. Sync it with Syncthing or Nextcloud; on the phone KeePassDX or Strongbox. For people who like to look after it themselves, and who really make copies.
   - The browser's own store: better than reusing passwords, tied to that browser, and open to whoever sits at the unlocked computer.
2. **One main password** that is strong and can be kept in the head: five or six random words (`shuf -n6 /usr/share/dict/words`, or the manager's own generator). They write it on paper once, and it goes where the passport is.
3. **Bring the old ones in**: the browser exports a CSV, the manager imports it. **That file is every password in plain text**: delete it at once with `shred -u`, also from the Trash and from where the cloud syncs, then empty the browser's store.
4. **Mail first**, because whoever has the mail account can reset all others. Then the bank, phone provider, Apple/Google/Microsoft, social media, shops with a card stored. New password, two-factor on. The rest whenever they sign in there.

## The second factor

Good to best: SMS (better than nothing) < codes from an app (Aegis on Android, Ente Auth, the manager itself) < passkeys and hardware keys (nobody can phish those). With two hardware keys, never one.

**Recovery codes** get printed or written down when it is switched on. Most people who are locked out had none. Before a new phone: move the authenticator first, then reset the old one.

## After a leak

`haveibeenpwned.com` tells which services lost an address (they look themselves). Change the password there, and **everywhere it was used too**. Look at signed-in devices, forwarding rules in the mail account, connected apps. Mails that quote an old password and want money: from the leak, nothing behind it, delete.

## What nobody needs

Changing passwords every three months, odd characters in short passwords, truthful answers to security questions (the manager can invent and keep them).

Families: shared folder for the Wi-Fi and the streaming, separate vaults for the rest, and someone they trust who gets in if something happens (emergency access, or the paper).

Do it in small steps, mail and bank today, and say what is left. ```remind``` in a week.
