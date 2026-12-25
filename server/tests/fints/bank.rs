//! A bank in memory that answers FinTS messages with made-up data.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use fints_client::codec::RawSegment;
use fints_client::codec::wire::tokenize;

/// Methods the way a bank describes them. An app, a list of numbers and a
/// reader that needs to know which one is meant.
pub const APP: &str = "940:2:SECUREGO:Decoupled::Banking-App:6:1:Freigabe:2048:J:2:N:0:0:N:J:00:0:N:1:20:1:1:N:J";
pub const APP_BY_HAND: &str = "940:2:SECUREGO:Decoupled::Banking-App:6:1:Freigabe:2048:J:2:N:0:0:N:N:00:0:N:1:20:1:1:J:N";
pub const READER: &str = "910:2:HHD1.3.0:HHD:1.3:chipTAN manuell:6:1:TAN-Nummer:3:J:2:N:0:0:N:N:00:0:N:1:::::";
pub const NAMED_READER: &str = "920:2:PHOTO:HHD:1.4:photoTAN:6:1:TAN-Nummer:3:J:2:N:0:0:N:J:00:2:N:2:::::";

pub const GIRO: &str = "202051::280:12030000+DE02120300000000202051+kunde+1+EUR+BEISPIEL ALEX++Girokonto++HKSAL:1+HKKAZ:1+HKCAZ:1";
pub const SAVINGS: &str = "303051::280:12030000+DE05120300000000303051+kunde+10+EUR+BEISPIEL ALEX++Sparbuch++HKSAL:1+HKKAZ:1";
pub const FIXED: &str = "404051::280:12030000+DE05120300000000404051+kunde+20+EUR+BEISPIEL ALEX++Anlage++HKSAL:1+HKKAZ:1";
pub const CARD: &str = "505051::280:12030000++kunde+50+EUR+BEISPIEL ALEX++Gold++HKSAL:1+HKKAZ:1";
pub const DEPOT: &str = "700001::280:12030000++kunde+30+EUR+BEISPIEL ALEX++Depot++HKWPD:1";

pub const DECEMBER: &str = "\r\n:20:STARTUMS\r\n:25:12030000/202051\r\n:28C:0\r\n:60F:C261201EUR1000,00\r\n\
    :61:2612021202DR12,34N177NONREF\r\n:86:177?00SEPA-UEBERWEISUNG?20SVWZ+Rechnung 4711?30EXAMPLEBIC?31DE75512108001245126199?32Kiosk am Eck\r\n\
    :61:2612051205CR2500,00N166NONREF\r\n:86:166?00GEHALT?20SVWZ+Lohn Dezember?32Beispiel GmbH\r\n:62F:C261205EUR3487,66\r\n-";
pub const LATER: &str = "\r\n:20:STARTUMS\r\n:25:12030000/202051\r\n:28C:0\r\n:60F:C261205EUR3487,66\r\n\
    :61:2612101210DR20,00N177NONREF\r\n:86:177?00SEPA-UEBERWEISUNG?20SVWZ+Kinokarten?32Lichtspielhaus\r\n:62F:C261210EUR3467,66\r\n-";

pub const CAMT: &str = r#"<?xml version="1.0" encoding="UTF-8"?><Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.052.001.08"><BkToCstmrAcctRpt>
<GrpHdr><MsgId>1</MsgId><CreDtTm>2026-12-22T08:00:00</CreDtTm></GrpHdr><Rpt><Id>1</Id><Acct><Id><IBAN>DE02120300000000202051</IBAN></Id><Ccy>EUR</Ccy></Acct>
<Ntry><Amt Ccy="EUR">12.34</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts><Cd>BOOK</Cd></Sts><BookgDt><Dt>2026-12-02</Dt></BookgDt><ValDt><Dt>2026-12-02</Dt></ValDt>
<NtryDtls><TxDtls><RltdPties><Cdtr><Pty><Nm>Kiosk am Eck</Nm></Pty></Cdtr></RltdPties><RmtInf><Ustrd>Rechnung 4711</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>
</Rpt></BkToCstmrAcctRpt></Document>"#;

pub fn depot(positions: &[&str]) -> String {
    let positions: String = positions.iter().map(|p| format!(":16R:FIN\r\n{p}\r\n:16S:FIN\r\n")).collect();
    format!("\r\n:16R:GENL\r\n:28E:1/ONLY\r\n:16S:GENL\r\n{positions}-")
}

pub struct Bank {
    pub url: String,
    desk: Arc<Mutex<Desk>>,
}

pub struct Desk {
    pub pin: String,
    pub tan: String,
    /// The methods the bank has, of which the user may use all.
    pub methods: Vec<&'static str>,
    /// Orders that want a confirmation. HKIDN stands for signing in.
    pub guarded: Vec<&'static str>,
    /// How often the bank answers that nobody has confirmed yet.
    pub waits: usize,
    pub challenge: String,
    pub picture: Vec<u8>,
    /// Orders the bank turns down, each with the code it gives.
    pub refused: HashMap<&'static str, &'static str>,
    pub accounts: Vec<&'static str>,
    pub pages: Vec<&'static str>,
    pub camt: bool,
    /// How far back it tells bookings.
    pub days: u16,
    pub holdings: Option<String>,
    pub devices: Vec<(u8, &'static str)>,
    pub seen: Vec<Seen>,
    open: Option<Vec<RawSegment>>,
}

/// A message as it came in.
#[derive(Clone, Debug)]
pub struct Seen {
    pub orders: Vec<String>,
    pub pin: String,
    pub method: String,
    pub device: String,
    pub product: String,
    /// The first day it asks bookings for.
    pub from: String,
}

impl Bank {
    pub async fn start() -> Bank {
        let desk = Arc::new(Mutex::new(Desk {
            pin: "geheim?+4711".into(),
            tan: "123456".into(),
            methods: vec![APP],
            guarded: vec![],
            waits: 0,
            challenge: "Bitte bestätigen".into(),
            picture: vec![],
            refused: HashMap::new(),
            accounts: vec![GIRO],
            pages: vec![DECEMBER],
            camt: false,
            days: 90,
            holdings: None,
            devices: vec![],
            seen: vec![],
            open: None,
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let router = Router::new().fallback(play).with_state(desk.clone());
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        Bank { url, desk }
    }

    pub fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// How many messages held this order.
    pub fn count(&self, order: &str) -> usize {
        self.desk().seen.iter().filter(|s| s.orders.iter().any(|o| o == order)).count()
    }
}

async fn play(State(desk): State<Arc<Mutex<Desk>>>, body: String) -> (StatusCode, String) {
    let message = BASE64.decode(body).unwrap();
    let answer = desk.lock().unwrap_or_else(|e| e.into_inner()).answer(&message);
    (StatusCode::OK, BASE64.encode(answer))
}

fn find<'a>(message: &'a [RawSegment], code: &str) -> Option<&'a RawSegment> {
    message.iter().find(|s| s.segment_type() == code)
}

fn latin(text: &str) -> Vec<u8> {
    encoding_rs::WINDOWS_1252.encode(text).0.into_owned()
}

fn binary(content: &[u8]) -> Vec<u8> {
    [format!("@{}@", content.len()).as_bytes(), content].concat()
}

impl Desk {
    fn answer(&mut self, message: &[u8]) -> Vec<u8> {
        let envelope = tokenize(message).unwrap();
        let head = &envelope[0];
        assert_eq!(head.deg(1).get_str(0).parse::<usize>().unwrap(), message.len(), "the size in the head");
        let number = head.deg(4).get_str(0);
        let sealed = find(&envelope, "HNVSD").unwrap().deg(1).get(0).as_bytes().unwrap().to_vec();
        let inner = tokenize(&sealed).unwrap();
        for (i, segment) in inner.iter().enumerate() {
            assert_eq!(usize::from(segment.segment_number()), i + 2, "segments are counted through");
        }
        assert_eq!(usize::from(envelope.last().unwrap().segment_number()), inner.len() + 2);

        let signature = find(&inner, "HNSHA").unwrap().deg(3);
        let (pin, tan) = (signature.get_str(0), signature.get_str(1));
        self.seen.push(Seen {
            orders: inner.iter().map(|s| s.segment_type().to_owned()).filter(|c| c.starts_with("HK")).collect(),
            pin: pin.clone(),
            method: find(&inner, "HNSHK").unwrap().deg(2).get_str(0),
            device: find(&inner, "HKTAN").map(|t| t.deg(11).get_str(0)).unwrap_or_default(),
            product: find(&inner, "HKVVB").map(|v| v.deg(4).get_str(0)).unwrap_or_default(),
            from: find(&inner, "HKKAZ").map(|k| k.deg(3).get_str(0)).unwrap_or_default(),
        });

        let answers = if pin == self.pin {
            self.orders(&inner, &tan)
        } else {
            vec![latin("HIRMG:2:2+9050::Teilweise fehlerhaft."), latin("HIRMS:3:2:3+9942::PIN falsch.")]
        };
        let mut content = vec![];
        for mut answer in answers {
            answer.push(b'\'');
            content.extend(answer);
        }
        let mut body = b"HNVSK:998:3+PIN:2+998+1+2::S1+1+2:2:13:@8@\0\0\0\0\0\0\0\0:5:1+280:12030000:kunde:V:0:0+0'HNVSD:999:1+".to_vec();
        body.extend(binary(&content));
        body.extend(latin(&format!("'HNHBS:9:1+{number}'")));
        let head = |size: usize| format!("HNHBK:1:3+{size:012}+300+D?+1+{number}+D?+1:{number}'");
        [latin(&head(head(0).len() + body.len())), body].concat()
    }

    fn orders(&mut self, message: &[RawSegment], tan: &str) -> Vec<Vec<u8>> {
        let mut out = vec![latin("HIRMG:2:2+0010::Nachricht entgegengenommen.")];
        if find(message, "HKEND").is_some() {
            return out;
        }
        if find(message, "HKIDN").is_some() {
            out.extend(self.about(message));
        }
        let hktan = find(message, "HKTAN");
        let hktan_number = hktan.map_or(0, |t| t.segment_number());
        if let Some(open) = self.open.take_if(|_| hktan.is_some_and(|t| t.deg(1).get_str(0) != "4")) {
            if hktan.unwrap().deg(1).get_str(0) == "S" {
                if self.waits > 0 {
                    self.waits -= 1;
                    self.open = Some(open);
                    out.push(latin(&format!("HIRMS:3:2:{hktan_number}+3956::Freigabe steht noch aus.")));
                    out.push(latin(&format!("HITAN:4:7:{hktan_number}+S++REF1")));
                    return out;
                }
            } else if tan != self.tan {
                self.open = Some(open);
                out.push(latin(&format!("HIRMS:3:2:{hktan_number}+9941::TAN falsch.")));
                return out;
            }
            out.push(latin(&format!("HIRMS:3:2:{hktan_number}+0020::Freigegeben.")));
            out.push(latin(&format!("HITAN:4:7:{hktan_number}+2++REF1")));
            out.extend(open.iter().flat_map(|order| self.data(order)));
            return out;
        }
        let orders: Vec<RawSegment> =
            message.iter().filter(|s| s.segment_type().starts_with("HK") && !matches!(s.segment_type(), "HKVVB" | "HKTAN" | "HKSYN")).cloned().collect();
        let for_devices = hktan.is_some_and(|t| t.deg(2).get_str(0) == "HKTAB");
        let guarded = orders.iter().any(|o| self.guarded.contains(&o.segment_type()));
        if guarded && hktan.is_some() && !for_devices {
            let method = find(message, "HNSHK").unwrap().deg(2).get_str(0);
            let code = if method == "940" { "3955::Bitte in der App freigeben." } else { "0030::Bitte TAN eingeben." };
            out.push(latin(&format!("HIRMS:3:2:{hktan_number}+{code}")));
            let mut hitan = latin(&format!("HITAN:4:7:{hktan_number}+4++REF1+{}", self.challenge));
            if !self.picture.is_empty() {
                hitan.push(b'+');
                hitan.extend(binary(&self.picture));
            }
            out.push(hitan);
            self.open = Some(orders);
            return out;
        }
        out.extend(orders.iter().flat_map(|order| self.data(order)));
        out
    }

    /// What the bank says about itself and the user.
    fn about(&self, message: &[RawSegment]) -> Vec<Vec<u8>> {
        let allowed: Vec<&str> = self.methods.iter().map(|m| &m[..3]).collect();
        let mut out = vec![format!("HIRMS:3:2:4+3920::Zugelassene Verfahren:{}", allowed.join(":"))];
        if let Some(sync) = find(message, "HKSYN") {
            out.push(format!("HISYN:5:4:{}+SYSTEM1", sync.segment_number()));
        }
        if find(message, "HKVVB").unwrap().deg(1).get_str(0) == "0" {
            out.push("HIBPA:6:3:4+7+280:12030000+Beispielbank+1+1+300+0".into());
            out.push("HISALS:7:6:4+1+1+0".into());
            out.push(format!("HIKAZS:8:6:4+1+1+0+{}:N:N", self.days));
            if self.camt {
                out.push("HICAZS:8:1:4+1+1+0+90:N:N:urn?:iso?:std?:iso?:20022?:tech?:xsd?:camt.052.001.08".into());
            }
            out.push("HIWPDS:9:6:4+1+1+0+J:N:N".into());
            if !self.devices.is_empty() {
                out.push("HITABS:9:4:4+1+1+0".into());
            }
            let guarded = |code| if self.guarded.contains(&code) { "J" } else { "N" };
            let orders: Vec<String> = ["HKSAL", "HKKAZ", "HKCAZ", "HKWPD"].iter().map(|c| format!("{c}:{}", guarded(c))).collect();
            out.push(format!("HIPINS:10:1:4+1+1+0+5:20:6:::{}", orders.join(":")));
            out.push(format!("HITANS:11:7:4+1+1+0+N:N:0:{}", self.methods.join(":")));
        }
        out.iter().map(|s| latin(s)).collect()
    }

    fn data(&mut self, order: &RawSegment) -> Vec<Vec<u8>> {
        let (code, number, version) = (order.segment_type(), order.segment_number(), order.segment_version());
        if let Some(refusal) = self.refused.get(code) {
            return vec![latin(&format!("HIRMS:3:2:{number}+{refusal}::Nicht ausgeführt."))];
        }
        match code {
            "HKIDN" => {
                let accounts = self.accounts.iter().map(|a| latin(&format!("HIUPD:13:6:4+{a}")));
                std::iter::once(latin(&format!("HIUPA:12:4:4+{}+1+0", order.deg(2).get_str(0)))).chain(accounts).collect()
            }
            "HKSAL" => vec![latin(&format!("HISAL:5:{version}:{number}+202051::280:12030000+Girokonto+EUR+C:3487,66:EUR:20261205"))],
            "HKKAZ" => {
                let page = order.deg(6).get_str(0).parse::<usize>().unwrap_or(0);
                let mut out = vec![];
                if page + 1 < self.pages.len() {
                    out.push(latin(&format!("HIRMS:3:2:{number}+3040::Weitere Daten:{}", page + 1)));
                }
                out.push([latin(&format!("HIKAZ:5:{version}:{number}+")), binary(&latin(self.pages[page]))].concat());
                out
            }
            "HKCAZ" => vec![
                [
                    latin(&format!("HICAZ:5:1:{number}+DE02120300000000202051:BYLADEM1001+urn?:iso?:std?:iso?:20022?:tech?:xsd?:camt.052.001.08+")),
                    binary(CAMT.as_bytes()),
                ]
                .concat(),
            ],
            "HKWPD" => match &self.holdings {
                Some(text) => vec![[latin(&format!("HIWPD:5:{version}:{number}+")), binary(&latin(text))].concat()],
                None => vec![latin(&format!("HIRMS:3:2:{number}+3010::Es liegen keine Einträge vor."))],
            },
            "HKTAB" => {
                let devices: String = self.devices.iter().map(|(status, name)| format!("+G:{status}{}{name}", ":".repeat(11))).collect();
                vec![latin(&format!("HITAB:5:4:{number}+0{devices}+L:1{}Liste", ":".repeat(11)))]
            }
            _ => panic!("nobody told the bank about {code}"),
        }
    }
}
