//! From all traces of a remote access tool on this computer to one line for the console.

use serde_derive::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// More would not help anybody who reads them.
const MOST_FINDS: usize = 60;
const MOST_PLACES: usize = 5;
pub const LONGEST_PLACE: usize = 200;

/// How a trace of a program looks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Running,
    /// A line in Windows' list of installed programs.
    Installed,
    Service {
        name: String,
        auto: bool,
    },
    /// Starts with Windows. `note` is where Windows keeps whether it may, without the root.
    Start {
        everybody: bool,
        note: String,
        name: String,
        on: bool,
    },
    Task {
        name: String,
        on: bool,
    },
    /// Nothing but a file.
    File,
}

impl What {
    /// Whether the program starts by itself this way.
    fn is_by_itself(&self) -> bool {
        match self {
            Self::Service { auto: on, .. } | Self::Start { on, .. } | Self::Task { on, .. } => *on,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    pub tool: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    /// Where the program is on the disk.
    #[serde(default)]
    pub place: String,
    pub what: What,
}

/// One line for each tool, always in the same order. `visits` has the last time that somebody
/// came in from another computer, by tool.
pub fn finds<'a>(
    traces: impl Iterator<Item = &'a Trace>,
    visits: &BTreeMap<String, i64>,
) -> Vec<Value> {
    let mut tools: BTreeMap<(&str, &str), Vec<&Trace>> = BTreeMap::new();
    for trace in traces {
        let traces = tools.entry((&trace.tool, &trace.name)).or_default();
        traces.push(trace);
    }
    tools
        .into_iter()
        .take(MOST_FINDS)
        .map(|((tool, name), mut traces)| {
            // What runs comes first, then what is installed, and single files last.
            let rank = |trace: &Trace| match trace.what {
                What::Running => 0,
                What::Installed => 1,
                What::File => 3,
                _ => 2,
            };
            traces.sort_by(|a, b| (rank(a), &a.place).cmp(&(rank(b), &b.place)));
            let state = match traces.first().map(|trace| rank(trace)) {
                Some(0) => "running",
                Some(3) => "file",
                _ => "installed",
            };
            let mut places: Vec<String> = Vec::new();
            for trace in traces.iter().filter(|trace| !trace.place.is_empty()) {
                let place: String = trace.place.chars().take(LONGEST_PLACE).collect();
                if places.len() < MOST_PLACES
                    && !places.iter().any(|known| known.eq_ignore_ascii_case(&place))
                {
                    places.push(place);
                }
            }
            let version = traces.iter().map(|trace| &trace.version).find(|version| !version.is_empty());
            json!({
                "tool": tool,
                "name": name,
                "state": state,
                "auto": traces.iter().any(|trace| trace.what.is_by_itself()),
                "version": version.cloned().unwrap_or_default(),
                "places": places,
                "visit": visits.get(tool).copied().unwrap_or_default(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trace(tool: &str, version: &str, place: &str, what: What) -> Trace {
        Trace {
            tool: tool.to_owned(),
            name: tool.to_uppercase(),
            version: version.to_owned(),
            place: place.to_owned(),
            what,
        }
    }

    fn service(auto: bool) -> What {
        What::Service {
            name: "AnyDesk".to_owned(),
            auto,
        }
    }

    #[test]
    fn soni_tools_make_one_line_of_all_traces() {
        let mut traces = vec![
            trace("teamviewer", "", r"C:\Users\a\Downloads\TeamViewer.exe", What::File),
            trace("anydesk", "", r"C:\Users\a\Desktop\AnyDesk.exe", What::File),
            trace("anydesk", "9.0", r"C:\Program Files\AnyDesk\AnyDesk.exe", service(true)),
            trace("anydesk", "9.0.4", r"C:\Program Files\AnyDesk", What::Installed),
            trace("anydesk", "", r"c:\program files\anydesk\anydesk.exe", What::File),
        ];
        let visits = BTreeMap::from([("anydesk".to_owned(), 1_798_640_591)]);
        let lines = finds(traces.iter(), &visits);
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[0],
            json!({
                "tool": "anydesk",
                "name": "ANYDESK",
                "state": "installed",
                "auto": true,
                "version": "9.0.4",
                "places": [
                    r"C:\Program Files\AnyDesk",
                    r"C:\Program Files\AnyDesk\AnyDesk.exe",
                    r"C:\Users\a\Desktop\AnyDesk.exe",
                ],
                "visit": 1_798_640_591,
            })
        );
        assert_eq!(lines[1]["state"], "file");
        assert_eq!((&lines[1]["auto"], &lines[1]["visit"]), (&json!(false), &json!(0)));

        // The order in which the traces were found does not matter.
        traces.reverse();
        assert_eq!(finds(traces.iter(), &visits)[1], lines[1]);
        assert_eq!(finds(traces.iter(), &visits)[0]["version"], "9.0.4");

        traces[1] = trace("anydesk", "", r"C:\Program Files\AnyDesk\AnyDesk.exe", What::Running);
        assert_eq!(finds(traces.iter(), &visits)[0]["state"], "running");
        let quiet = [trace("anydesk", "", "", service(false))];
        let line = &finds(quiet.iter(), &visits)[0];
        assert_eq!((&line["state"], &line["auto"]), (&json!("installed"), &json!(false)));
    }

    #[test]
    fn soni_tools_keep_the_lines_short() {
        let many: Vec<Trace> = (0..200)
            .map(|n| trace(&format!("t{}", n % 100), "", &format!("{n}{}", "é".repeat(500)), What::File))
            .collect();
        let lines = finds(many.iter(), &BTreeMap::new());
        assert_eq!(lines.len(), MOST_FINDS);
        let same: Vec<Trace> = (0..9).map(|n| trace("t", "", &n.to_string(), What::File)).collect();
        let lines = finds(same.iter(), &BTreeMap::new());
        assert_eq!(lines[0]["places"].as_array().map(Vec::len), Some(MOST_PLACES));
    }

    #[test]
    fn soni_tools_traces_survive_a_restart() {
        let traces = vec![
            trace("a", "1", "x", service(true)),
            trace("b", "", "", What::Installed),
            trace(
                "c",
                "",
                "",
                What::Start {
                    everybody: false,
                    note: "S-1-5-21-1".to_owned(),
                    name: "c.lnk".to_owned(),
                    on: true,
                },
            ),
        ];
        let text = serde_json::to_string(&traces).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Trace>>(&text).unwrap(), traces);
    }
}
