//! The port of FAP against the upstream C++ (N00byEdge/FAP, ac3c005) on real
//! StarCraft: `tests/data/fap_upstream.txt` is what the dump bot of
//! `D:\scai\comparison\fap17` computed. Every scenario lists its inputs
//! (`in`), the units FAP built out of them (`fu`) and the survivors after
//! `simulate` (`out`); the port replays the inputs and must produce the same
//! `fu` and `out` lines.

mod answer;

use bwapi::UnitType;
use bwapi_sdk::adapter::{FapUpgrades, fap_unit_of_type};
use bwapi_sdk::fap::{Battle, Options, Side, Simulator, Unit};

/// One unit of a scenario: side, type, x, y, hp, shields, cooldown,
/// elevation, attackers.
type Input = (u8, u32, i32, i32, i32, i32, i32, i32, i32);

struct Scenario {
    frames: u32,
    splash: bool,
    inputs: Vec<Input>,
    fu: Vec<String>,
    out: Vec<String>,
}

fn parse(text: &str) -> Vec<Scenario> {
    let mut scenarios = Vec::new();
    let mut current: Option<Scenario> = None;
    for line in text.lines() {
        let mut fields = line.split(' ');
        match fields.next() {
            Some("scenario") => {
                if let Some(done) = current.take() {
                    scenarios.push(done);
                }
                let _ = fields.next();
                let _ = fields.next(); // "frames"
                let frames: u32 = fields.next().unwrap().parse().unwrap();
                let splash = fields.next().is_some_and(|f| f == "splash");
                current = Some(Scenario {
                    frames,
                    splash,
                    inputs: Vec::new(),
                    fu: Vec::new(),
                    out: Vec::new(),
                });
            }
            Some("in") => {
                let values: Vec<i64> = fields.map(|f| f.parse().unwrap()).collect();
                let input = (
                    values[0] as u8,
                    values[1] as u32,
                    values[2] as i32,
                    values[3] as i32,
                    values[4] as i32,
                    values[5] as i32,
                    values[6] as i32,
                    values[7] as i32,
                    values[8] as i32,
                );
                current.as_mut().unwrap().inputs.push(input);
            }
            Some("fu") => current.as_mut().unwrap().fu.push(line.to_owned()),
            Some("out") => current.as_mut().unwrap().out.push(line.to_owned()),
            _ => {}
        }
    }
    if let Some(done) = current {
        scenarios.push(done);
    }
    scenarios
}

/// The unit of an input line, as the adapter builds it.
fn unit_of(
    (_side, type_id, x, y, hp, shields, cooldown, elevation, attackers): &Input,
) -> Unit<i32> {
    let ty = UnitType::from_id(*type_id as i32);
    let mut unit = fap_unit_of_type(
        ty,
        *attackers,
        &FapUpgrades {
            stimmed: false,
            ..FapUpgrades::default()
        },
    );
    unit.x = *x;
    unit.y = *y;
    unit.health = *hp;
    unit.shields = *shields;
    unit.elevation = *elevation;
    unit.attack_cooldown_remaining = *cooldown;
    unit.data = *type_id as i32;
    unit
}

fn side(index: u8) -> Side {
    if index == 0 {
        Side::First
    } else {
        Side::Second
    }
}

#[test]
fn fap_matches_the_upstream_dump() {
    let text = std::fs::read_to_string(answer::data().join("fap_upstream.txt")).unwrap();
    let scenarios = parse(&text);
    assert_eq!(scenarios.len(), 64, "the dump holds 64 scenarios");

    let mut problems: Vec<String> = Vec::new();
    for (index, scenario) in scenarios.iter().enumerate() {
        let mut simulator = Simulator::with_capacity(64);
        let battle = simulator.battle(Options {
            tank_splash: scenario.splash,
        });
        let run = |battle: &mut Battle<'_, i32>| {
            for input in &scenario.inputs {
                let (index, unit) = (input.0, unit_of(input));
                battle.add(side(index), unit).unwrap();
            }
        };
        let mut battle = battle;
        run(&mut battle);
        check_fu(index, scenario, &battle, &mut problems);
        battle.run(scenario.frames);
        check_out(index, scenario, &battle, &mut problems);
    }

    assert!(
        problems.is_empty(),
        "{} problems, first:\n{}",
        problems.len(),
        problems[0]
    );
}

/// The `fu` lines: what FAP built out of the inputs.
fn check_fu(
    index: usize,
    scenario: &Scenario,
    battle: &Battle<'_, i32>,
    problems: &mut Vec<String>,
) {
    let expected: Vec<&str> = scenario.fu.iter().map(|l| l.as_str()).collect();
    let mut actual = Vec::new();
    for side_index in [0u8, 1] {
        for unit in battle.units(side(side_index)) {
            let fields: Vec<String> = [
                unit.data.to_string(),
                unit.x.to_string(),
                unit.y.to_string(),
                unit.health.to_string(),
                unit.max_health.to_string(),
                unit.armor.to_string(),
                unit.shields.to_string(),
                unit.max_shields.to_string(),
                unit.shield_armor.to_string(),
                unit.speed.to_bits().to_string(),
                unit.speed_squared.to_bits().to_string(),
                i32::from(unit.flying).to_string(),
                unit.elevation.to_string(),
                unit.ground_damage.to_string(),
                unit.ground_cooldown.to_string(),
                unit.ground_max_range_squared.to_string(),
                unit.ground_min_range_squared.to_string(),
                damage_type_id(unit.ground_damage_type).to_string(),
                unit.air_damage.to_string(),
                unit.air_cooldown.to_string(),
                unit.air_max_range_squared.to_string(),
                unit.air_min_range_squared.to_string(),
                damage_type_id(unit.air_damage_type).to_string(),
                unit_size_id(unit.unit_size).to_string(),
                i32::from(unit.is_organic).to_string(),
                unit.attacker_count.to_string(),
                unit.attack_cooldown_remaining.to_string(),
                unit.data.to_string(),
            ]
            .into_iter()
            .collect();
            actual.push(format!("fu {side_index} {}", fields.join(" ")));
        }
    }
    compare(index, "fu", &expected, &actual, problems);
}

/// The `out` lines: the survivors of `simulate`.
fn check_out(
    index: usize,
    scenario: &Scenario,
    battle: &Battle<'_, i32>,
    problems: &mut Vec<String>,
) {
    let expected: Vec<&str> = scenario.out.iter().map(|l| l.as_str()).collect();
    let mut actual = Vec::new();
    for side_index in [0u8, 1] {
        for unit in battle.units(side(side_index)) {
            actual.push(format!(
                "out {side_index} {} {} {} {} {}",
                unit.data, unit.x, unit.y, unit.health, unit.shields
            ));
        }
    }
    compare(index, "out", &expected, &actual, problems);
}

fn compare(
    index: usize,
    what: &str,
    expected: &[&str],
    actual: &[String],
    problems: &mut Vec<String>,
) {
    for (line, (a, b)) in expected.iter().zip(actual.iter()).enumerate() {
        if a != b {
            problems.push(format!(
                "scenario {index} {what} line {line}:\n  C++ {a}\n  port {b}"
            ));
            if problems.len() > 8 {
                return;
            }
        }
    }
    if expected.len() != actual.len() {
        problems.push(format!(
            "scenario {index} {what}: {} C++ lines, {} port lines",
            expected.len(),
            actual.len()
        ));
    }
}

fn damage_type_id(t: bwapi_sdk::fap::DamageType) -> i32 {
    use bwapi_sdk::fap::DamageType as D;
    match t {
        D::Independent => 0,
        D::Explosive => 1,
        D::Concussive => 2,
        D::Normal => 3,
        D::IgnoreArmor => 4,
        D::None => 5,
        D::Unknown => 6,
    }
}

fn unit_size_id(t: bwapi_sdk::fap::UnitSizeType) -> i32 {
    use bwapi_sdk::fap::UnitSizeType as S;
    match t {
        S::Independent => 0,
        S::Small => 1,
        S::Medium => 2,
        S::Large => 3,
        S::None => 4,
        S::Unknown => 5,
    }
}
