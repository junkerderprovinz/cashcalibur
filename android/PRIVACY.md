# Privacy policy: CashCalibur Android app

Last updated: 31 December 2026.

## The short version

The app shows and changes what is on the CashCalibur server you run yourself, and
that server is the only one it talks to. It has no accounts with us, no
advertising and no analytics. Your bookings, balances and receipts never pass
through us.

## What is stored on your phone

We get none of this, and uninstalling the app deletes all of it.

- The address of your server and, if you chose to trust a certificate the server
  made itself, the SHA-256 fingerprint of that certificate.
- The cookie that keeps you signed in, encrypted with a key that never leaves the
  Android keystore. Your password is not stored.
- Your settings for this phone: look, language, app lock, the picture on the
  overview, whether amounts are hidden and whether notifications are on.
- If the widget is on your home screen, the figures it showed last.
- If notifications are on, a short ID for each one you have already seen, so it
  doesn't come twice.
- While you attach a receipt with the camera, that photo. The next photo replaces
  it, and Android may clear it at any time.

Signing out deletes the cookie, the figures of the widget and the list of
notifications. The address of your server, the settings and the last receipt
photo stay. Your bookings and accounts are never written to the phone's storage,
the app fetches them each time it starts. It takes no part in Android's own
backup, so on a new phone you sign in and set it up again.

## What leaves your phone

### To your own server

Everything you enter goes to the address you typed in, over HTTPS or HTTP as that
address says. With HTTP, others on the same network could read along, so use
HTTPS when you open the server from outside your home.

If you turn on notifications, the app asks your server for news about once an
hour. No push service takes part, neither Google's nor anyone else's.

What your server does with your data is up to you. It only contacts a bank or an
AI service after you or somebody else on that server has connected one. That
connection runs from the server and not from the phone.

### When you speak instead of typing

Voice input uses the speech recognition of your phone, which opens when you tap
the microphone. Depending on your phone, its provider may process what you say on
its own servers, and that provider's privacy policy applies. CashCalibur gets
only the recognised text.

### When you open a link or a PDF

Links open in your browser, for example to GitHub, to the donation pages or to
your bank when you connect it. A PDF receipt opens in the PDF app of your phone.
The app itself sends nothing there.

The app makes no other network requests.

## Permissions

| Permission | Used for |
| --- | --- |
| Internet and network state | Reaching your server, and asking for news only when there is a connection. |
| Biometrics | The app lock. Android checks your fingerprint, face or PIN and tells the app only whether it matched. |
| Notifications | Telling you about your money, such as a contract that got more expensive. Asked for when you first turn them on. |
| Start at boot | Asking for news again after the phone was restarted. |

Photos are taken by your camera app and files are picked in Android's own window,
so the app needs no permission for the camera or your files. It sees only what
you pick.

## Deleting your data

- **Sign out** to remove what belongs to you from the phone.
- **Uninstall the app** to delete everything it stored.
- What is on your server stays there until you delete it on the server.

## Who is responsible

Georg Düringer (Halleluja Design)
privacy@halleluja.design

We receive no personal data through the app. If you write to us, we use your
message only to answer it. Under the EU General Data Protection Regulation you
have the right to access, correct and delete such data, to restrict or object to
its processing, and to complain to a data protection supervisory authority.

## Children

The app is a tool for managing money and is not directed at children.

## Changes

When this policy changes, the date at the top changes with it, and every change
is visible in the repository's history.

## Source

The app is free software under the AGPL-3.0. Everything described here can be
checked against the source:
https://github.com/junkerderprovinz/cashcalibur/tree/main/android
