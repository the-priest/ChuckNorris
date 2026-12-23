---
name: family-computer
description: "Set up a computer for children, parents or grandparents: simple, safe, with limits where wanted and help from afar. Use for kids' accounts, screen time or a PC for somebody not used to one."
license: MIT
metadata:
  title: A computer for the family
  group: computer
  credit: Chuck
  hint: kids, parents, grandparents
  when: grandma/grandpa/grandmother/grandfather/my mum/my mom/my dad/my parents/elderly/my mother/my father + computer/laptop/pc/tablet + set up/for/easy/simple, kids/kid/child/children/son/daughter + account/computer/pc/limit/screen time/internet/filter/block/time on, limit/block/restrict + how long/time/play/games/internet/youtube + son/daughter/kid/kids/child/children, parental control/parental controls/screen time/child safe/childproof, mother/father/mum/mom/dad/grandma/grandpa/grandmother/grandfather/parents/aunt/uncle/80 year old/75 year old/70 year old + computer/laptop/pc/tablet + simple/easy/set up/old/safe/learn/settings/right for
---

# A computer for the family

## For parents and grandparents

Ask first: what do they want to **do** with it? Video calls, photos, mail, bank, recipes? Four things, done well.

- **One screen, big signs.** Browser, photos, video call, mail on the desktop or dock, everything else out of sight. Text 125 to 150 %, big pointer, high contrast. Their own words as names: "Pictures of the family".
- Mint (Cinnamon) or whatever looks like what they know. **Don't change it again** once they are used to it.
- An account without administrator rights. Updates and backups by themselves (```skill updates```, ```skill backups```). Browser with uBlock Origin: most traps for them are advertisements. Pop-ups and notification requests of web pages off.
- No password at start when it stands safely at home, or a short one on paper. The other passwords in a manager you look after with them, and the paper at a safe place.
- **Help from afar**: RustDesk or Tailscale, tried out before you need it: ```skill remote-access```.
- Fraud: practise the sentence "I'll hang up and call you". Nobody from the bank or Microsoft calls. Nobody asks for codes. Write it on a card beside the screen.
- A page with big pictures, "How do I …", for *their* four things, printed. Make it as a PDF with screenshots (```screen```), then watch them do it once, without helping.

## For children

Technology helps, talking does more: say openly what is set and why. Nothing secret; secret watching gets found and costs trust. The older, the less of it.

- **An account of their own** without administrator rights. `useradd -m -s /bin/bash <name>`, `passwd <name>`; not in `sudo` or `wheel`. Their home closed to others and the parents' to them (`chmod 750`).
- **Time**: GNOME: Settings › Wellbeing for oneself, `malcontent` for which apps a child may open. KDE and everything else: Timekpr-nExt: hours per day, times of day, a warning before the end. Let them save their game.
- **Web**: at the router, so that it holds for tablet and console too: a filtering DNS (`family.cloudflare-dns.com`, `family-filter-dns.cleanbrowsing.org`), or the router's own child protection. No filter catches everything.
- **YouTube**: YouTube Kids or a supervised account; autoplay off. Games: look at the age rating **and** at chat and purchases; no card stored.
- Phones and tablets: Family Link (Android), Screen Time (Apple). They have more effect than anything on the PC.
- Things worth having: GCompris (2 to 10), Tux Paint, Scratch, Luanti, Kdenlive, a chat with *known* people only.

Rules that work are few, agreed on together, and hold for the parents at the table too. Suggest them, don't preach.

Done when you've signed in as that person and seen what they see: the four things work, the limits hold (try to get round them once), help from afar connects.
