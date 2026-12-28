//! The names the control keeps for itself (`src/control_names.rs`) against the code data: a name
//! that is on none of the lists stays a possible program.

use std::collections::HashSet;
use std::path::PathBuf;

use gedit_nc::control_names::{control_name, ControlName};
use gedit_nc::json::Json;
use gedit_nc::lex;

fn load(path: &str) -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    let text = std::fs::read_to_string(root.join(path)).unwrap();
    Json::parse(&text).unwrap()
}

fn compiled(profile: &str) -> lex::CompiledProfile {
    let effective = load(&format!("effective/{profile}/defaults.json"));
    lex::compile_profile(effective.get("profile")).unwrap()
}

#[test]
fn the_names_of_a_sinumerik_are_told_apart() {
    for profile in ["sinumerik", "sinumerik-mill"] {
        let cp = compiled(profile);
        let cases = [
            (
                ControlName::Setting,
                "WALIMON walimof WALCS0 WALCS10 GFRAME100 CDON CDOF2 NEWCONF WORKPIECE \
                 GROUP_BEGIN GROUP_END CYCLE150 FGROUP GET GETD RELEASE SETAL WRITE MMC COUPDEF SPCON GOTOS \
                 LOCK UNLOCK RESET DELDTG FTOC RDISABLE STOPREOF SYNFCT",
            ),
            (
                ControlName::Action,
                "COUPON COUPONC TRAILON LEADON EXECTAB TCA RETB CYCLE782",
            ),
            (
                ControlName::Cycle,
                "CYCLE60 CYCLE63 CYCLE64 CYCLE899 CYCLE802 CYCLE977 POCKET1",
            ),
            // `CYCLE123` may be the user's, and a string or an interrupt can run a program.
            (
                ControlName::Unknown,
                "WALIMONS WALCS GFRAME DRILLING PART1 L100 CYCLE123 CYCLE EXECSTRING SETINT HOME",
            ),
        ];
        for (kind, names) in cases {
            for name in names.split_whitespace() {
                assert_eq!(control_name(name, &cp), kind, "{profile} {name}");
            }
        }
    }
    for profile in ["fanuc-gcode", "heidenhain-klartext", "okuma-osp"] {
        assert_eq!(
            control_name("WALIMON", &compiled(profile)),
            ControlName::Unknown
        );
    }
}

/// The code data says more about the names it has, so the lists must not answer for them.
#[test]
fn no_name_of_the_code_data_is_on_a_list() {
    for database in ["sinumerik", "sinumerik-mill"] {
        let codes = load(&format!("codes/{database}.json"));
        let names: HashSet<&str> = codes
            .get("codes")
            .items()
            .iter()
            .filter_map(|entry| entry.get("code").as_str())
            .collect();
        assert!(names.len() > 100);
        let cp = compiled(database);
        for name in names {
            assert_eq!(
                control_name(name, &cp),
                ControlName::Unknown,
                "{database} {name}"
            );
        }
    }
}
