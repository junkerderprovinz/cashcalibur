# Privacy policy: CashCalibur

Last updated: 1 January 2027. Applies to the CashCalibur server and the Android
app, from version 1.0.0, until this date changes.

## The short version

CashCalibur keeps your finances on a server you run yourself, and the Android app
talks to that server only. I run no service for it. There is no advertising, no
tracking, no analytics and no crash reporting, and nothing about you or your
money is sent to me.

## What your server stores

- Accounts, transactions, contracts, goals, loans, trips and receipts, along with
  your settings.
- The access details for banks, exchanges and AI services that you enter.
- The people you invite: their names, their passwords as a hash, their passkeys,
  and for every device that is signed in its IP address, its browser or app and
  when it was last seen.
- Backups, every night.

The database and the receipts are encrypted. The key is in the file `key` in the
same folder. It is readable until you set a password. After that only the machine
the server runs on, the owner's password or a recovery code opens it. Where the
server finds nothing to recognise its machine by, the key stays readable, so keep
that folder private.

If somebody else runs the server you sign in to, they are responsible for what is
stored there. Please ask them how they handle it.

## What the Android app stores

- The address of your server, and the fingerprint of its certificate if you chose
  to trust one Android does not know.
- Your sign-in, encrypted with a key from the Android Keystore.
- The figures the widget showed last, which notifications were already shown, and
  a few settings such as whether amounts are hidden.
- Pictures, receipts and downloads it has just opened, in its cache. Receipts are
  deleted from it once you sign out.

All of it is in the app's private storage, which other apps cannot read, and it is
left out of Android's cloud backup. Uninstalling the app removes it. Your finances
stay on the server.

## What leaves your server

The server connects to others only for what you use:

- **Banks and exchanges you connect**, directly or through the service you pick,
  such as Enable Banking, with the access details you entered. They handle your
  data under their own terms.
- **Wallet addresses you add** go to public block explorers, which answer with the
  balance and the transactions.
- **Prices and exchange rates.** If you hold coins, CoinGecko is asked for their
  prices by their symbols. If you hold shares or funds, the server downloads the
  public trade lists of the Munich exchange and looks yours up itself. Exchange
  rates come from the European Central Bank and, if you use the hryvnia, the
  National Bank of Ukraine.
- **An AI service**, only once you turn it on. It gets what the task needs, such as
  the payee and amount of a transaction, a photo of a receipt or the figures
  behind a question. With an Ollama of your own, that stays with you.
- **Notifications in a browser**, if you allow them, go through the push service of
  that browser. They are encrypted, so the service cannot read them.
- **Looking for an update** asks GitHub for the newest version, when you press the
  button.

Each of these sees the IP address of your server, as with any connection.

## What leaves your phone

- **To your server:** everything you enter, photograph or look at in the app. Use
  HTTPS when you reach it over the internet. Over plain HTTP, others on the way
  could read along.
- **Notifications** need no push service. The app asks your server about once an
  hour.
- **Dictation** is done by the speech recognition of your phone, such as the one
  from Google. Your voice goes to that service under its own terms, and CashCalibur
  only gets the text.
- **Links you tap**, such as the sign-in page of your bank or a donation page, open
  in your browser.
- **Files you save or share** go where you send them.

## Permissions of the Android app

- **Network access and network state**, to reach your server and to notice when the
  phone is offline.
- **Notifications**, if you turn them on.
- **Run at startup**, so notifications go on after the phone restarts.
- **Biometrics**, while the app lock is on. Android checks your fingerprint, face or
  PIN itself and tells CashCalibur only whether it was right.

Photos of receipts are taken with the camera app of your phone, so CashCalibur has
no access to the camera. It sees only the pictures and files you pick.

## Your choices and your data

You can change, export and delete everything in CashCalibur yourself. To remove it
all, delete the data folder on your server along with your backups, and uninstall
the app. As I hold no data about you, there is nothing for me to hand over or
delete.

## Who is responsible

Georg Düringer (Halleluja Design)
privacy@halleluja.design

## Children

CashCalibur is a tool for managing money and is not directed at children.

## Changes

A change to this policy is published here, with a new date at the top, and listed
in the release notes of the version it applies to.

## Source

CashCalibur is open source, so every statement here can be checked against the
code: <https://github.com/junkerderprovinz/cashcalibur>
