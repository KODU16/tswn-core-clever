//! 验证新技能的真实命中次数、倍率、随机属性和名字熟练度。
use crate::{
    Character,
    battle::Battle,
    damage::{DamageCause, DamageElement, DamageType},
    skills,
    weather::{WeatherKind, WeatherPeriod},
};
fn arena(seed: u32) -> Battle {
    let mut b = Battle::from_raw("a@red\n\nb@blue", &seed.to_string(), 2000).unwrap();
    b.weather_plan.periods.clear();
    for m in &mut b.members {
        m.character.hp = 100000;
        m.character.attrs[8] = 100000;
        m.character.attrs[1] = 0;
        m.character.attrs[5] = 0;
        m.character.attrs[3] = 0;
        for id in 0..skills::SKILL_CAPACITY {
            m.character.skills.set_level(id, 0);
        }
    }
    b.members[0].character.attrs[0] = 64;
    b.members[0].character.attrs[4] = 64;
    b.members[0].character.attrs[3] = 10000;
    b
}
#[test]
fn piercing_attempts_six_hits_and_never_selects_an_ally() {
    let mut b = Battle::from_raw("a@red\nally@red\n\nb@blue\nc@blue", "piercing", 2000).unwrap();
    b.weather_plan.periods.clear();
    for m in &mut b.members {
        m.character.hp = 100000;
        m.character.attrs[8] = 100000;
        for id in 0..skills::SKILL_CAPACITY {
            m.character.skills.set_level(id, 0);
        }
    }
    b.members[0].character.skills.set_level(skills::PIERCING, 128);
    let mut events = Vec::new();
    b.cast_skill(0, 2, skills::PIERCING, &mut events).unwrap();
    let hits: Vec<_> = events.iter().filter(|e| e.damage.is_some()).collect();
    assert_eq!(hits.len(), 6);
    assert!(hits.iter().all(|e| e.subject == 2 || e.subject == 3));
}
#[test]
fn every_third_piercing_hit_adds_rend_for_the_following_damage() {
    let mut checked = false;
    for seed in 0..64 {
        let mut b = arena(seed);
        b.members[0].character.skills.set_level(skills::PIERCING, 128);
        let mut reference = b.clone();
        let mut actual = Vec::new();
        b.cast_skill(0, 1, skills::PIERCING, &mut actual).unwrap();
        let damage: Vec<_> = actual.iter().filter_map(|e| e.damage).collect();
        if damage.len() != 6 || damage.iter().any(|&n| n == 0) {
            continue;
        }
        let mut plain = Vec::new();
        for _ in 0..6 {
            let pool = reference.candidates(0, false, true);
            let t = reference.pick(&pool).unwrap();
            reference.strike(0, t, skills::PIERCING, DamageType::Physical, 0.13, &mut plain).unwrap();
        }
        let base: Vec<_> = plain.iter().filter_map(|e| e.damage).collect();
        for i in 0..6 {
            assert_eq!(damage[i], base[i] + if i == 3 { 24 } else { 0 });
        }
        assert_eq!(b.members[1].character.piercing_hits, 0);
        assert_eq!(b.members[1].character.negative.rend_stacks, 1);
        assert_eq!(
            b.deal_damage(0, 1, 10, DamageType::Physical, DamageCause::BasicAttack).unwrap().actual,
            34
        );
        assert_eq!(b.members[1].character.negative.rend_stacks, 0);
        checked = true;
        break;
    }
    assert!(checked);
}
#[test]
fn rend_applies_to_all_damage_sources_but_survives_misses_and_zero_damage() {
    for cause in [
        DamageCause::BasicAttack,
        DamageCause::Skill(17),
        DamageCause::Ongoing,
        DamageCause::Reflection,
        DamageCause::Trap,
    ] {
        let mut b = arena(1);
        b.members[1].character.negative.rend_stacks = 2;
        let kind = if matches!(cause, DamageCause::Skill(17)) {
            DamageType::Spell
        } else {
            DamageType::Physical
        };
        assert_eq!(b.deal_damage(0, 1, 3, kind, cause).unwrap().actual, 51);
        assert_eq!(b.members[1].character.negative.rend_stacks, 0);
    }
    let mut b = arena(2);
    b.members[1].character.negative.rend_stacks = 1;
    b.deal_damage(0, 1, 0, DamageType::Physical, DamageCause::BasicAttack).unwrap();
    assert_eq!(b.members[1].character.negative.rend_stacks, 1);
    b.members[1].character.positive.shield = 20;
    b.deal_damage(0, 1, 10, DamageType::Physical, DamageCause::BasicAttack).unwrap();
    assert_eq!(b.members[1].character.negative.rend_stacks, 1);
    b.weather_plan.periods = vec![WeatherPeriod {
        start_round: 1,
        duration: 100,
        kind: WeatherKind::Sandstorm,
    }];
    b.deal_damage(0, 1, 10, DamageType::Physical, DamageCause::BasicAttack).unwrap();
    assert_eq!(b.members[1].character.negative.rend_stacks, 1);
}
#[test]
fn charged_piercing_uses_three_times_the_thirteen_percent_power() {
    let mut checked = false;
    for seed in 0..64 {
        let mut b = arena(seed);
        let mut expected = b.clone();
        let pool = expected.candidates(0, false, true);
        expected.pick(&pool);
        let power = expected.power(0, DamageType::Physical);
        b.members[0].character.skills.set_level(skills::PIERCING, 128);
        b.members[0].character.positive.charge = true;
        let mut events = Vec::new();
        b.cast_skill(0, 1, skills::PIERCING, &mut events).unwrap();
        let damage = events.iter().find_map(|e| e.damage).unwrap();
        if damage > 0 {
            assert_eq!(damage, (power * 3.0 * 0.13 / 64.0).ceil() as i32);
            checked = true;
            break;
        }
    }
    assert!(checked);
}
#[test]
fn chaos_bomb_rolls_three_flavors_and_charge_changes_count_not_per_bomb_power() {
    let mut flavors = std::collections::BTreeSet::new();
    let mut counts = std::collections::BTreeSet::new();
    for seed in 0..128 {
        let mut normal = arena(seed);
        normal.members[0].character.skills.set_level(skills::CHAOS_BOMB, 128);
        let mut charged = normal.clone();
        charged.members[0].character.positive.charge = true;
        // 对齐正常施放用于抽取颗数的随机字节，比较同一颗炸弹的威力。
        charged.action_rng.byte();
        let mut x = Vec::new();
        let mut y = Vec::new();
        normal.cast_skill(0, 1, skills::CHAOS_BOMB, &mut x).unwrap();
        charged.cast_skill(0, 1, skills::CHAOS_BOMB, &mut y).unwrap();
        let a: Vec<_> = x.iter().filter(|e| e.damage.is_some()).collect();
        let b: Vec<_> = y.iter().filter(|e| e.damage.is_some()).collect();
        assert!((1..=2).contains(&a.len()));
        assert_eq!(b.len(), 3);
        assert_eq!(a[0].damage, b[0].damage);
        counts.insert(a.len());
        for e in a {
            if e.damage_type == Some(DamageType::Physical) {
                flavors.insert("physical");
            } else if e.element == Some(DamageElement::Fire) {
                assert!(e.text.contains("火属性伤害"));
                flavors.insert("fire");
            } else if e.damage_type == Some(DamageType::Spell) {
                flavors.insert("spell");
            }
        }
    }
    assert_eq!(counts.len(), 2);
    assert_eq!(flavors.len(), 3);
}
#[test]
fn sweep_threshold_is_strictly_above_half_hp_and_charge_is_default() {
    let mut checked = false;
    for seed in 0..64 {
        let base = arena(seed);
        let mut rng_probe = base.clone();
        let power = rng_probe.power(0, DamageType::Physical);
        let mut hit = true;
        for (hp, charged, scale) in [(5000, false, 1.1), (5001, false, 1.4), (5000, true, 3.3), (5001, true, 4.2)] {
            let mut b = base.clone();
            b.members[0].character.skills.set_level(skills::SWEEP, 128);
            b.members[0].character.positive.charge = charged;
            b.members[1].character.attrs[8] = 10000;
            b.members[1].character.hp = hp;
            let mut events = Vec::new();
            b.cast_skill(0, 1, skills::SWEEP, &mut events).unwrap();
            let damage = events.iter().find_map(|e| e.damage).unwrap();
            if damage == 0 {
                hit = false;
                break;
            }
            assert_eq!(damage, (power * scale / 64.0).ceil() as i32);
        }
        if hit {
            checked = true;
            break;
        }
    }
    assert!(checked);
}
#[test]
fn six_new_skills_are_name_derived_and_enrage_is_never_an_active_choice() {
    let mut found = std::collections::BTreeSet::new();
    let mut rage = None;
    for i in 0..10000 {
        let c = Character::from_name(&format!("new-skill-{i}@team")).unwrap();
        for id in skills::TRAP..=skills::ASSAULT {
            if c.skills.level(id).unwrap_or(0) > 0 {
                found.insert(id);
                if id == skills::ENRAGE {
                    rage = Some(c.clone());
                }
            }
        }
        if found.len() == 6 {
            break;
        }
    }
    assert_eq!(found.len(), 6);
    let c = rage.unwrap();
    let mut rng = crate::rng::Random::new(b"passive");
    for _ in 0..100 {
        assert_eq!(c.skills.select_where(&mut rng, |id| id == skills::ENRAGE), None);
    }
    let mut b = arena(1);
    b.members[0].character.skills.set_level(skills::ENRAGE, 128);
    assert!(b.cast_skill(0, 1, skills::ENRAGE, &mut Vec::new()).is_err());
}
#[test]
fn phantom_uses_name_derived_half_hp() {
    let mut b = arena(3);
    b.members[0].character.attrs[8] = 1000;
    b.members[0].character.hp = 1000;
    b.members[0].character.skills.set_level(24, 128);
    let mut events = Vec::new();
    b.spawn_skill(0, 24, &mut events).unwrap();
    let expected = Character::from_minion_name("a?shadow@red").unwrap();
    let phantom = &b.members[2];
    assert_eq!(phantom.minion_kind.as_deref(), Some("phantom"));
    assert_eq!(phantom.character.attrs[..7], expected.attrs[..7]);
    assert_eq!(phantom.character.attrs[8], expected.attrs[8] / 2);
    assert_eq!(phantom.character.hp, phantom.character.attrs[8] as i32);
    assert!(phantom.character.skills.levels().iter().all(|&level| level == 0));
}

#[test]
fn battle_ends_when_only_minions_remain() {
    let mut b = arena(6);
    b.members[0].character.skills.set_level(24, 128);
    b.spawn_skill(0, 24, &mut Vec::new()).unwrap();
    b.members[0].character.hp = 0;
    b.members[1].character.hp = 0;
    assert!(b.is_done());
    assert_eq!(b.winner_team(), None);
}

#[test]
fn summon_uses_name_derived_two_sevenths_and_owner_def_res() {
    let mut b = arena(4);
    b.members[0].character.attrs[1] = 77;
    b.members[0].character.attrs[5] = 88;
    b.members[0].character.skills.set_level(22, 128);
    let mut events = Vec::new();
    b.spawn_skill(0, 22, &mut events).unwrap();
    let expected = Character::from_minion_name("a?summon@red").unwrap();
    let summon = &b.members[2].character;
    assert_eq!(b.members[2].minion_kind.as_deref(), Some("summon"));
    assert_eq!(summon.attrs[0], 0);
    assert_eq!(summon.attrs[4], 0);
    assert_eq!(summon.attrs[1], 77);
    assert_eq!(summon.attrs[5], 88);
    assert_eq!(summon.attrs[8], (expected.attrs[8] * 2 / 7).max(1));
    assert_eq!(summon.hp, summon.attrs[8] as i32);
    assert!(summon.skills.levels().iter().all(|&level| level == 0));
}

#[test]
fn clone_decays_owner_attributes_with_original_coefficient() {
    const CLONE_ATTR_DECAY: f64 = 0.779_999_971_389_770_5;
    let mut b = arena(5);
    b.members[0].character.attrs = [100, 90, 80, 70, 60, 50, 40, 200, 1000];
    b.members[0].character.hp = 1000;
    b.members[0].character.skills.set_level(23, 64);
    let before = b.members[0].character.attrs;
    let mut events = Vec::new();
    b.spawn_skill(0, 23, &mut events).unwrap();
    let owner = &b.members[0].character;
    let clone = &b.members[2].character;
    for index in 0..7 {
        let decayed = ((f64::from(before[index])) * CLONE_ATTR_DECAY).ceil() as u32;
        assert_eq!(owner.attrs[index], decayed.max(1));
        assert_eq!(clone.attrs[index], owner.attrs[index]);
    }
    assert_eq!(owner.attrs[8], 500);
    assert_eq!(owner.hp, 500);
    // 2.0 平衡：分身保留发动前的体力上限与当前体力。
    assert_eq!(clone.attrs[8], before[8]);
    assert_eq!(clone.hp, before[8] as i32);
    assert!(clone.skills.level(23).unwrap() >= 1);
}
