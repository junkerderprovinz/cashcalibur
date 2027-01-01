"""The download buttons the README shows, read by gen_download_buttons.py.

Each entry names a button the generator knows and where it leads. The rows,
their order, the colours and the words are the generator's, the same in every
repository.
"""

import json
from urllib.parse import quote

REPO = "cashcalibur"
RELEASE = "https://github.com/junkerderprovinz/cashcalibur/releases/latest/download/"

BUTTONS = {
    "unraid": "https://ca.unraid.net/apps?q=cashcalibur",
    "mos": "https://mos-official.net/apps.html?search=CashCalibur",
    "zimaos": "https://github.com/junkerderprovinz/zimaos-apps#install",
    "umbrel": "https://github.com/junkerderprovinz/umbrel-apps#install",
    "truenas-yaml": "https://github.com/junkerderprovinz/truenas-apps#cashcalibur",
    "proxmox": "#proxmox-ve",
    "synology": "#synology",
    "qnap": "#qnap",
    "ugreen": "#ugreen",
    "compose": "https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/compose.yaml",
    "source": "https://github.com/junkerderprovinz/cashcalibur/releases/latest",
    # No listing yet, so these two are drawn without a link. The listings'
    # addresses go here once they exist.
    "google-play": None,
    "f-droid": None,
    "obtainium": "https://apps.obtainium.imranr.dev/redirect?r=obtainium://app/" + quote(json.dumps({
        "id": "cashcalibur.halleluja.design",
        "url": "https://github.com/junkerderprovinz/cashcalibur",
        "author": "junkerderprovinz",
        "name": "CashCalibur",
    }, separators=(",", ":")), safe=""),
    "apk": RELEASE + "cashcalibur-android.apk",
}
