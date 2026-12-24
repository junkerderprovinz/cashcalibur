//! Asks which phones and readers a user has registered for their TANs. The
//! library sends the name of one along but cannot ask for the list.

use fints_client::SessionState;
use fints_client::codec::RawSegment;
use fints_client::codec::wire::tokenize;
use fints_client::transport::Transport;
use jiff::ZonedDateTime;

use super::{Access, refused};
use crate::error::{Error, Result};

/// Versions whose answer is understood.
const VERSIONS: std::ops::RangeInclusive<u16> = 2..=5;

/// The devices in use. Empty when the bank does not tell.
pub async fn devices(line: &dyn Transport, access: &Access, product: &str, state: &SessionState) -> Result<Vec<String>> {
    let offered = state.bpd().and_then(|bpd| bpd.job("HKTAB")?.offered().filter(|v| VERSIONS.contains(v)).max());
    let Some(version) = offered else { return Ok(vec![]) };
    let (Some(method), user) = (&state.tan_method, state.user_id.as_str()) else { return Ok(vec![]) };
    let tan_version = state.tan_methods().iter().find(|m| &m.security_function == method).map_or(6, |m| m.hktan_version);
    let mut talk = Talk { line, access, user, method: method.as_str(), system: state.system_id.as_str(), dialog: "0".into(), number: 0 };

    let hello = [
        format!("HKIDN:3:2+280:{}+{}+{}+1", access.code, escaped(user), escaped(talk.system)),
        format!("HKVVB:4:3+{}+{}+1+{}+1.0", state.bpd_version, state.upd_version, escaped(product)),
        // A list of devices needs no TAN. Banks want some device named here
        // and ignore which.
        format!("HKTAN:5:{tan_version}+4+HKTAB+++++++++noreference"),
    ];
    let mut answer = talk.send(&hello).await?;
    if !answer.iter().any(|s| s.segment_type() == "HITAB") {
        answer = talk.send(&[format!("HKTAB:3:{version}+0+A")]).await?;
    }
    if let Err(e) = talk.send(&[format!("HKEND:3:1+{}", escaped(&talk.dialog))]).await {
        tracing::warn!("end the dialog: {}", e.code());
    }
    Ok(answer.iter().filter(|s| s.segment_type() == "HITAB").flat_map(names).collect())
}

fn names(list: &RawSegment) -> Vec<String> {
    let place = if list.segment_version() < 5 { 12 } else { 13 };
    // Paper lists have no name, and only devices of status 1 are active.
    let usable = list.degs.iter().skip(2).filter(|d| d.get_str(0) != "L" && d.get_str(1) == "1");
    usable.map(|d| d.get_str(place)).filter(|n| !n.is_empty()).collect()
}

struct Talk<'a> {
    line: &'a dyn Transport,
    access: &'a Access,
    user: &'a str,
    method: &'a str,
    system: &'a str,
    dialog: String,
    number: u32,
}

impl Talk<'_> {
    /// Signs orders, sends them and takes the answer out of its envelope.
    async fn send(&mut self, orders: &[String]) -> Result<Vec<RawSegment>> {
        self.number += 1;
        let message = self.message(orders);
        let unclear = |_| Error::Upstream("service_unclear");
        let mut answer = tokenize(&self.line.send(&self.access.address, &message).await.map_err(refused)?).map_err(unclear)?;
        if let Some(sealed) = answer.iter().find(|s| s.segment_type() == "HNVSD") {
            let inner = tokenize(sealed.deg(1).get(0).as_bytes().unwrap_or_default()).map_err(unclear)?;
            answer.extend(inner);
        }
        if let Some(head) = answer.iter().find(|s| s.segment_type() == "HNHBK") {
            self.dialog = head.deg(3).get_str(0);
        }
        let codes = answer.iter().filter(|s| matches!(s.segment_type(), "HIRMG" | "HIRMS")).flat_map(|s| s.degs.iter().skip(1)).map(|d| d.get_str(0));
        match codes.into_iter().find(|c| c.starts_with('9')) {
            Some(code) => {
                tracing::warn!("the list of devices: the bank answered {code}");
                Err(Error::Upstream("bank_refused"))
            }
            None => Ok(answer),
        }
    }

    fn message(&self, orders: &[String]) -> Vec<u8> {
        let Talk { user, system, method, dialog, number, .. } = self;
        let (user, system, dialog) = (escaped(user), escaped(system), escaped(dialog));
        let (code, pin) = (&self.access.code, escaped(&self.access.pin));
        let now = ZonedDateTime::now().strftime("%Y%m%d:%H%M%S").to_string();
        let profile = if *method == "999" { 1 } else { 2 };
        let last = orders.len() + 3;
        let mut inner = latin(&format!("HNSHK:2:4+PIN:{profile}+{method}+1+1+1+1::{system}+1+1:{now}+1:999:1+6:10:16+280:{code}:{user}:S:0:0'"));
        for order in orders {
            inner.extend(latin(order));
            inner.push(b'\'');
        }
        inner.extend(latin(&format!("HNSHA:{last}:2+1++{pin}'")));

        let mut body = latin(&format!("HNVSK:998:3+PIN:{profile}+998+1+1::{system}+1:{now}+2:2:13:@8@"));
        body.extend([0; 8]);
        body.extend(latin(&format!(":5:1+280:{code}:{user}:V:0:0+0'HNVSD:999:1+@{}@", inner.len())));
        body.extend(inner);
        body.extend(latin(&format!("'HNHBS:{}:1+{number}'", last + 1)));

        let tail = format!("+300+{dialog}+{number}'");
        let size = "HNHBK:1:3+".len() + 12 + tail.len() + body.len();
        let mut message = latin(&format!("HNHBK:1:3+{size:012}{tail}"));
        message.extend(body);
        message
    }
}

fn latin(text: &str) -> Vec<u8> {
    encoding_rs::WINDOWS_1252.encode(text).0.into_owned()
}

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '?' | '+' | ':' | '\'' | '@') {
            out.push('?');
        }
        out.push(c);
    }
    out
}
