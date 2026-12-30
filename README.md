# CashCalibur

A calm finance tracker for your own server. It shows what is left until payday, where your money goes and which contracts are coming up, on a phone as well as on a desk.

- Fetches accounts over FinTS, Enable Banking and similar services, from crypto exchanges and from wallet addresses. You can also import bank statements or type in what you spend.
- Sorts bookings into your own categories and subcategories, with rules you can change.
- Keeps an eye on contracts, savings goals, loans and trips.
- Keeps receipts with their bookings, tells you before a guarantee runs out and packs a year of tax papers into one file.
- Lets you invite as many people as you like. Each has their own sign-in and accounts, and picks who else sees one.
- Can ask a model on your own Ollama, or a cloud service you choose, to suggest categories, read receipts and answer questions. This is off until you turn it on.

The interface is in German for now.

## Run it

There is no published image yet, so build it from the source:

```sh
git clone https://github.com/junkerderprovinz/cashcalibur && cd cashcalibur
docker build -t cashcalibur .
docker run -d --name cashcalibur -p 4480:4480 -e TZ=Europe/Berlin -v ./config:/config cashcalibur
```

Then open `http://<your server>:4480`. Everything it stores is in `/config`, encrypted with the file `key` in there. Without that file only a backup brings your data back, so keep the two together and the folder private.

| Variable | Default | What it does |
| --- | --- | --- |
| `PORT` | `4480` | Port the server listens on |
| `DATA_DIR` | `/config` | Folder for the database, receipts and backups |
| `TZ` | `UTC` | Your time zone. It decides when a new day begins and when the nightly backup runs |
| `ALLOWED_HOSTS` | | Host names, separated by commas, that may open the app while it has no password |
| `TRUSTED_PROXY` | | IP addresses or networks of your reverse proxy, separated by commas. The app needs them to tell visitors apart |
| `FINTS_PRODUCT` | | Your FinTS product number. You can also enter it in the settings. |

Backups go to `/config/backups` every night. To use another folder, map it into the container before you enter it in the settings. A backup whose database is larger than 256 MB can't be uploaded. Put the file into the backup folder on the server and restore it from the list.

## With or without a password

You can use CashCalibur at home without a password. Until you set one, it only answers under an IP address or a local name such as `server.local` or `server.fritz.box`, which stops other websites from reaching it through your browser. Anyone in your network can still open it, though.

Set a password under Einstellungen > Sperre before you make it reachable from outside. That also encrypts the backups, including those already in the backup folder, and seals the file `key`, so that a copy of `/config` opens only with your password or a recovery code. The passwords of people you invite don't open it. If you move the folder to another machine, CashCalibur asks for your password or a recovery code once. CashCalibur recognizes a machine by its mainboard, or by a built-in disk that does not hold `/config`. Without either, and always on Windows, the key stays readable and Einstellungen > Sperre says so.

Your recovery codes are on the same page. Each works once. Besides opening a moved folder, one also signs you in when the phone with your authenticator app is gone, and lets you set a new password when you forgot yours. People you invite have codes of their own, which only replace their phone. All of these come along when you restore a backup with a password on another server. Yours no longer open a moved folder there, so make new ones once you are in.

With neither the password nor a recovery code at hand, click "Passwort vergessen?" and take the code from the container log. Recovery codes made before that stop working, so make new ones afterwards.

If somebody may know your old password, set a new one and turn on "Jemand kennt vielleicht mein altes Passwort" in the window that opens next. CashCalibur makes a backup, encrypts everything with a new key and gives you five new recovery codes in place of the old ones. The app is closed while it does that, usually for a few minutes. Copies of `/config` and backups you keep elsewhere still open with the old password.

The fingerprint or face lock on the same page keeps out curious glances and anyone who picks up your unlocked phone. It does not stop somebody who knows their way around a browser.

To use a domain without a password, list it in `ALLOWED_HOSTS`.

## Work on it

The server is written in Rust, the web client in Solid with [GlimStone](https://github.com/junkerderprovinz/glimstone).

```sh
cd web && npm ci && npm run build
cd ../server && cargo test
cargo run --example demo   # made-up bookings on http://localhost:4481
```

## License

[AGPL-3.0](LICENSE)
