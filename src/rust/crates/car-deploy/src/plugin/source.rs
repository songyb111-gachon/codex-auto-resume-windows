//! Get-InstalledPluginSource and Get-MarketplaceRoot. Only a valid list
//! proves absence. A missing reply can never authorize removal by name.
use super::{
    Cli, MARKET,
    transport::{Reply, Transport},
};
use crate::event::{Answer, PluginCommand};

#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    Late,
    Unavailable,
    Absent,
    Found(String),
}

// The script checks syntax here. Resolution belongs to the later ownership check.
fn absolute(path: &str) -> bool {
    let sep = |b: u8| matches!(b, b'/' | b'\\');
    match path.as_bytes() {
        [drive, b':', slash, ..] if drive.is_ascii_alphabetic() => sep(*slash),
        [a, b, tail @ ..] if sep(*a) && sep(*b) => {
            let mut parts = tail.split(|b| sep(*b));
            parts.next().is_some_and(|s| !s.is_empty())
                && parts.next().is_some_and(|s| !s.is_empty())
        }
        _ => false,
    }
}

// ConvertFrom-Json refuses case-colliding properties. Never take the
// first of two spellings as proof that a source belongs to this home.
fn field<'a>(
    keys: impl Iterator<Item = &'a car_machine::json::Str>,
    wanted: &str,
) -> Option<usize> {
    let mut found = keys
        .enumerate()
        .filter(|(_, k)| k.as_str().is_some_and(|s| s.eq_ignore_ascii_case(wanted)));
    let (index, _) = found.next()?;
    found.next().is_none().then_some(index)
}

// Validate the whole bounded document, including unrelated entries, before
// a projection can turn an unreadable answer into permission to remove.
fn unique(value:&car_machine::json::Value)->Option<()>{
    use car_machine::json::Value;
    match value{
        Value::Object(fields)=>{
            let mut seen=std::collections::BTreeSet::new();
            for (name,child) in fields.iter(){
                if !seen.insert(name.as_str()?.to_lowercase()){return None;}
                unique(child)?;
            }
        }
        Value::Array(items)=>{for child in items{unique(child)?;}}
        _=>{}
    }
    Some(())
}

fn listed(text: &str, plugin: Option<&str>) -> Option<Source> {
    let parsed = car_machine::json::from_slice_bounded(text.as_bytes(), 100).ok()?;
    unique(&parsed)?;
    let mut top = parsed.into_object().ok()?;
    let list = if plugin.is_some() {
        "installed"
    } else {
        "marketplaces"
    };
    let (_, entries) = top.shift_remove_index(field(top.keys(), list)?)?;
    let mut found = Source::Absent;
    for item in entries.into_array().ok()? {
        let mut entry = item.into_object().ok()?;
        let mut take = |name: &str| {
            let index = field(entry.keys(), name)?;
            entry.shift_remove_index(index).map(|(_, v)| v)
        };
        let name = take("name")?.into_text().ok()?;
        let name = name.as_str()?;
        let Some(plugin) = plugin else {
            if name.is_empty() {
                return None;
            }
            if name.eq_ignore_ascii_case(MARKET) {
                let root = take("root")?.into_text().ok()?;
                let path = root.as_str().filter(|s| !s.trim().is_empty())?;
                return Some(Source::Found(path.to_owned()));
            }
            continue;
        };
        if name.trim().is_empty() {
            return None;
        }
        if !name.eq_ignore_ascii_case(plugin) {
            continue;
        }
        let market = take("marketplaceName")?.into_text().ok()?;
        let market = market.as_str().filter(|s| !s.trim().is_empty())?;
        if !market.eq_ignore_ascii_case(MARKET) {
            continue;
        }
        if found != Source::Absent {
            return None;
        }
        let mut fields = take("source")?.into_object().ok()?;
        let (_, path) = fields.shift_remove_index(field(fields.keys(), "path")?)?;
        let path = path.into_text().ok()?;
        found = Source::Found(path.as_str().filter(|s| absolute(s))?.to_owned());
    }
    Some(found)
}

impl Cli {
    pub fn plugin_source(&self, io: &mut impl Transport, name: &str) -> Answer<Source> {
        let mut reply = self.invoke(io, PluginCommand::ListPlugins, None)?;
        if matches!(reply, Reply::Exit { code: 2, .. }) {
            reply = self.invoke(io, PluginCommand::ListAll, None)?;
        }
        Ok(match reply {
            Reply::Late => Source::Late,
            Reply::Exit { code: 0, out, .. } => {
                listed(&out, Some(name)).unwrap_or(Source::Unavailable)
            }
            _ => Source::Unavailable,
        })
    }

    pub fn marketplace(&self, io: &mut impl Transport) -> Answer<Source> {
        Ok(match self.invoke(io, PluginCommand::ListMarkets, None)? {
            Reply::Exit { code: 0, out, .. } => listed(&out, None).unwrap_or(Source::Unavailable),
            _ => Source::Unavailable,
        })
    }
}
