use pomodoro_core::{Action, Control, Engine, Phase, Prompt, Settings};

fn engine() -> Engine {
    Engine::new(Settings::default(), 0)
}

#[test]
fn break_requires_acceptance_and_gets_its_full_duration() {
    let mut timer = engine();
    assert!(!timer.act(Action::TakeBreak, 20 * 60));
    timer.observe(25 * 60, Some(0), false);
    assert_eq!(timer.snapshot(25 * 60).prompt, Some(Prompt::TakeBreak));
    timer.observe(27 * 60, Some(0), false);
    assert_eq!(timer.snapshot(27 * 60).phase, Phase::Working);
    assert_eq!(timer.snapshot(27 * 60).prompt, Some(Prompt::TakeBreak));
    assert!(timer.act(Action::TakeBreak, 27 * 60));
    assert_eq!(timer.snapshot(27 * 60).phase, Phase::Break);
    assert_eq!(timer.snapshot(27 * 60).seconds_remaining, 5 * 60);
    timer.observe(32 * 60, Some(0), false);
    assert_eq!(timer.snapshot(32 * 60).prompt, Some(Prompt::BreakComplete));
    assert!(timer.act(Action::ResumeWork, 33 * 60));
    assert_eq!(timer.snapshot(33 * 60).phase, Phase::Working);
    assert_eq!(timer.snapshot(33 * 60).seconds_remaining, 25 * 60);
}

#[test]
fn clock_mode_reminds_at_the_deadline_and_respects_snooze() {
    let mut timer = engine();
    timer.observe(1499, None, false);
    assert_eq!(timer.snapshot(1499).seconds_remaining, 1);
    assert_eq!(timer.snapshot(1499).prompt, None);
    timer.observe(1500, None, false);
    assert_eq!(timer.snapshot(1500).prompt, Some(Prompt::TakeBreak));
    assert!(timer.act(Action::Snooze, 1501));
    timer.observe(1800, None, false);
    assert_eq!(timer.snapshot(1800).prompt, None);
    timer.observe(1801, None, false);
    assert_eq!(timer.snapshot(1801).prompt, Some(Prompt::TakeBreak));
}

#[test]
fn returning_before_ten_minutes_does_not_prompt() {
    let mut timer = engine();
    timer.observe(599, Some(599), false);
    timer.observe(601, Some(2), false);
    assert_eq!(timer.snapshot(601).prompt, None);
}

#[test]
fn quiet_work_counts_and_the_same_gap_is_only_asked_about_once() {
    let mut timer = engine();
    timer.observe(10 * 60, Some(600), false);
    assert_eq!(timer.snapshot(600).prompt, None);
    timer.observe(601, Some(0), false);
    assert_eq!(timer.snapshot(601).prompt, Some(Prompt::Away));
    assert!(timer.act(Action::WasWorking, 620));
    assert_eq!(timer.snapshot(620).seconds_remaining, 880);
    timer.observe(621, Some(0), false);
    assert_eq!(timer.snapshot(621).prompt, None);
}

#[test]
fn asking_at_the_deadline_then_confirming_work_offers_a_break() {
    let mut timer = Engine::new(
        Settings {
            break_minutes: 20,
            ..Settings::default()
        },
        0,
    );
    timer.observe(1500, Some(900), false);
    assert_eq!(timer.snapshot(1500).prompt, Some(Prompt::Away));
    assert!(timer.act(Action::WasWorking, 1510));
    timer.observe(1510, Some(910), false);
    assert_eq!(timer.snapshot(1510).prompt, Some(Prompt::TakeBreak));
}

#[test]
fn an_away_confirmation_starts_a_fresh_interval_from_the_return() {
    let mut timer = Engine::new(
        Settings {
            break_minutes: 20,
            ..Settings::default()
        },
        0,
    );
    timer.observe(1500, Some(900), false);
    timer.observe(1540, Some(1), false);
    assert_eq!(timer.snapshot(1540).prompt, Some(Prompt::Away));
    assert!(timer.act(Action::WasAway, 1560));
    assert_eq!(timer.snapshot(1560).seconds_remaining, 1479);
}

#[test]
fn idle_query_failure_cannot_look_like_a_return() {
    let mut timer = engine();
    timer.observe(600, Some(600), false);
    timer.observe(610, None, false);
    assert_eq!(timer.snapshot(610).prompt, None);
    assert!(!timer.snapshot(610).idle_available);
    timer.observe(1500, None, false);
    assert_eq!(timer.snapshot(1500).prompt, Some(Prompt::TakeBreak));
}

#[test]
fn a_valid_return_after_a_failed_sample_can_use_the_confirmed_gap() {
    let mut timer = engine();
    timer.observe(600, Some(600), false);
    timer.observe(610, None, false);
    timer.observe(620, Some(0), false);
    assert_eq!(timer.snapshot(620).prompt, Some(Prompt::Away));

    timer.observe(621, Some(1), true);
    assert_eq!(timer.snapshot(621).prompt, None);
    assert_eq!(timer.pending_prompt(), Some(Prompt::Away));
    timer.observe(630, Some(0), false);
    assert_eq!(timer.snapshot(630).prompt, Some(Prompt::Away));
}

#[test]
fn a_lock_spanning_work_expiry_counts_toward_the_break_offer() {
    let mut timer = engine();
    timer.observe(710, Some(700), false);
    timer.observe(800, Some(790), true);
    timer.observe(1500, Some(1490), true);
    assert_eq!(timer.snapshot(1500).prompt, None);
    timer.observe(1520, Some(1510), false);
    assert_eq!(timer.snapshot(1520).prompt, Some(Prompt::BreakChoice));
    timer.observe(1521, Some(1), false);
    assert_eq!(timer.snapshot(1521).prompt, Some(Prompt::BreakChoice));
}

#[test]
fn an_unanswered_reminder_upgrades_once_and_stays_on_return() {
    let mut timer = engine();
    timer.observe(1500, Some(120), false);
    let original = timer.prompt_id();
    timer.observe(1679, Some(299), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::TakeBreak));
    timer.observe(1680, Some(300), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::BreakChoice));
    assert_eq!(timer.prompt_id(), original + 1);
    timer.observe(1800, Some(0), false);
    timer.observe(1900, Some(0), false);
    assert_eq!(timer.snapshot(1900).inactive_minutes, Some(7));
    assert_eq!(timer.prompt_id(), original + 1);
    assert!(timer.act(Action::StartWork, 1900));
    assert_eq!(timer.snapshot(1900).seconds_remaining, 1500);
    assert_eq!(timer.completed_breaks(), 0);
    assert_eq!(timer.pending_prompt(), None);
    assert_eq!(timer.snapshot(1900).inactive_minutes, None);
}

#[test]
fn first_input_at_the_boundary_preserves_the_gap_but_short_gaps_do_not_add_up() {
    let mut timer = engine();
    timer.observe(1500, Some(180), false);
    timer.observe(1619, Some(0), false);
    timer.observe(1918, Some(299), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::TakeBreak));
    timer.observe(1919, Some(0), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::BreakChoice));
    assert_eq!(timer.snapshot(1919).inactive_minutes, Some(5));
    assert!(timer.act(Action::TakeBreak, 1920));
    assert_eq!(timer.snapshot(1920).seconds_remaining, 300);
}

#[test]
fn work_expiry_prefers_the_three_choices_but_preserves_an_earlier_question() {
    let mut timer = engine();
    timer.observe(1500, Some(900), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::BreakChoice));
    let mut timer = engine();
    timer.observe(1499, Some(899), false);
    timer.observe(1500, Some(0), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::BreakChoice));
    let mut timer = engine();
    timer.observe(1000, Some(700), false);
    timer.observe(1001, Some(0), false);
    timer.observe(1500, Some(499), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::Away));
    assert!(timer.act(Action::WasWorking, 1510));
    timer.observe(1511, Some(510), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::TakeBreak));
    timer.observe(1810, Some(809), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::BreakChoice));
}

#[test]
fn clock_fallback_counts_only_time_waiting_for_an_answer() {
    let mut timer = engine();
    timer.observe(1500, None, false);
    timer.observe(1799, None, false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::TakeBreak));
    timer.observe(1800, None, false);
    timer.observe(1801, Some(0), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::BreakChoice));
    assert_eq!(timer.snapshot(1801).inactive_minutes, None);
    assert!(timer.act(Action::Snooze, 1801));
    assert_eq!(timer.snapshot(1801).seconds_remaining, 300);
    timer.observe(2101, None, false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::TakeBreak));
}

#[test]
fn both_extensions_can_offer_fresh_work() {
    let mut timer = Engine::new(
        Settings {
            break_minutes: 1,
            ..Settings::default()
        },
        0,
    );
    assert!(timer.act(Action::Snooze, 1500));
    timer.observe(1800, Some(60), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::BreakChoice));
    assert!(timer.act(Action::TakeBreak, 1800));
    timer
        .control(Control::EditRemaining, Some(120), 1800)
        .unwrap();
    for now in [1800, 1820, 1840, 1860] {
        timer.observe(now, Some(0), false);
    }
    assert!(timer.act(Action::ExtendWork, 1860));
    timer.observe(1920, Some(60), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::BreakChoice));
    assert!(timer.act(Action::StartWork, 1920));
    assert_eq!(timer.snapshot(1920).seconds_remaining, 1500);
}

#[test]
fn idle_time_and_sleep_count_once_even_if_unlock_resets_input() {
    let mut timer = engine();
    timer.observe(1500, Some(120), false);
    timer.observe(1500, None, true);
    timer.observe(1650, None, true);
    assert_eq!(timer.snapshot(1650).prompt, None);
    timer.observe(1680, Some(0), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::BreakChoice));
    assert_eq!(timer.snapshot(1680).inactive_minutes, Some(5));
    timer.control(Control::Reset, None, 1681).unwrap();
    timer
        .control(Control::EditRemaining, Some(10), 1681)
        .unwrap();
    timer.observe(1691, Some(500), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::TakeBreak));
}

#[test]
fn a_wake_without_input_keeps_the_same_gap_running() {
    let mut timer = engine();
    timer.observe(1500, Some(120), false);
    timer.observe(1500, None, true);
    timer.observe(1600, Some(220), false);
    timer.observe(1679, Some(299), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::TakeBreak));
    timer.observe(1680, Some(300), false);
    assert_eq!(timer.pending_prompt(), Some(Prompt::BreakChoice));
    timer.observe(1740, Some(0), false);
    timer.observe(1800, None, true);
    timer.observe(2500, Some(0), false);
    assert_eq!(timer.snapshot(2500).inactive_minutes, Some(6));
}

#[test]
fn ignores_idle_time_from_before_app_start() {
    let mut timer = Engine::new(Settings::default(), 1000);
    timer.observe(1010, Some(950), false);
    timer.observe(1020, Some(0), false);
    assert_eq!(timer.snapshot(1020).prompt, None);
}

#[test]
fn updating_work_duration_preserves_the_work_already_counted() {
    let mut timer = engine();
    let settings = Settings {
        work_minutes: 30,
        ..Settings::default()
    };
    timer.update_settings(settings, 20 * 60).unwrap();
    assert_eq!(timer.snapshot(20 * 60).seconds_remaining, 10 * 60);
    let invalid = Settings {
        work_minutes: 0,
        ..settings
    };
    assert!(timer.update_settings(invalid, 20 * 60).is_err());
    assert_eq!(timer.snapshot(20 * 60).settings, settings);
}

#[test]
fn work_inactivity_uses_the_configured_threshold_at_the_exact_boundary() {
    let settings = Settings {
        work_inactivity_minutes: 2,
        ..Settings::default()
    };
    let mut timer = Engine::new(settings, 0);
    timer.observe(119, Some(119), false);
    assert_eq!(timer.snapshot(119).prompt, None);
    timer.observe(120, Some(0), false);
    assert_eq!(timer.snapshot(120).prompt, Some(Prompt::Away));
}

#[test]
fn editing_current_work_keeps_the_default_and_advances_the_dial() {
    let mut timer = engine();
    timer
        .control(Control::EditRemaining, Some(120), 600)
        .unwrap();
    let edited = timer.snapshot(600);
    assert_eq!(edited.settings.work_minutes, 25);
    assert_eq!(
        (edited.seconds_remaining, edited.duration_seconds),
        (120, 1500)
    );
    assert_eq!(timer.snapshot(660).seconds_remaining, 60);
    timer.observe(720, None, false);
    assert_eq!(timer.snapshot(720).prompt, Some(Prompt::TakeBreak));
    assert!(timer.act(Action::TakeBreak, 720));
    timer.control(Control::Skip, None, 730).unwrap();
    assert_eq!(timer.snapshot(730).seconds_remaining, 1500);
}

#[test]
fn editing_a_running_break_preserves_activity_and_keeps_counting() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 100).unwrap();
    timer.observe(100, Some(0), false);
    timer.observe(120, Some(0), false);
    timer
        .control(Control::EditRemaining, Some(120), 130)
        .unwrap();
    timer.observe(140, Some(0), false);
    timer.observe(160, Some(0), false);
    let active = timer.snapshot(160);
    assert_eq!(active.prompt, Some(Prompt::BreakActivity));
    assert_eq!(
        (active.seconds_remaining, active.duration_seconds),
        (90, 300)
    );
    assert!(timer.act(Action::ContinueBreak, 160));
    timer.observe(249, Some(89), false);
    assert_eq!(timer.snapshot(249).seconds_remaining, 1);
    timer.observe(250, Some(90), false);
    assert!(timer.snapshot(250).awaiting_return);
}

#[test]
fn editing_above_the_dial_scale_extends_it_and_reset_restores_the_default() {
    let mut timer = engine();
    timer
        .control(Control::EditRemaining, Some(1800), 10)
        .unwrap();
    assert_eq!(timer.snapshot(10).duration_seconds, 1800);
    assert_eq!(timer.snapshot(20).seconds_remaining, 1790);
    let current = timer.snapshot(20);
    assert!(timer.control(Control::EditRemaining, Some(0), 20).is_err());
    assert!(timer
        .control(Control::EditRemaining, Some(86_401), 20)
        .is_err());
    assert_eq!(timer.snapshot(20), current);
    timer.control(Control::Reset, None, 20).unwrap();
    assert_eq!(timer.snapshot(20).seconds_remaining, 1500);
    assert_eq!(timer.snapshot(20).duration_seconds, 1500);
}

#[test]
fn live_setting_subtracts_elapsed_time_across_pause_and_a_one_time_edit() {
    let mut timer = engine();
    timer.control(Control::Pause, None, 600).unwrap();
    timer
        .control(Control::EditRemaining, Some(120), 700)
        .unwrap();
    let settings = Settings {
        work_minutes: 40,
        ..Settings::default()
    };
    timer.update_settings(settings, 1000).unwrap();
    let updated = timer.snapshot(1000);
    assert!(updated.paused);
    assert_eq!(
        (updated.seconds_remaining, updated.duration_seconds),
        (1800, 2400)
    );
    timer.control(Control::Resume, None, 1100).unwrap();
    assert_eq!(timer.snapshot(1200).seconds_remaining, 1700);
}

#[test]
fn shortening_to_elapsed_or_below_defers_through_reset_and_preserves_scale() {
    let mut timer = engine();
    let before = timer.snapshot(600);
    for minutes in [10, 2] {
        timer
            .update_settings(
                Settings {
                    work_minutes: minutes,
                    ..Settings::default()
                },
                600,
            )
            .unwrap();
        let deferred = timer.snapshot(600);
        assert_eq!(deferred.settings.work_minutes, minutes);
        assert_eq!(deferred.seconds_remaining, 900);
        assert_eq!(deferred.duration_seconds, 1500);
        assert_eq!(deferred.prompt, None);
        assert_eq!(deferred.timer_id, before.timer_id);
    }
    timer.control(Control::Reset, None, 601).unwrap();
    assert_eq!(timer.snapshot(601).seconds_remaining, 120);
}

#[test]
fn a_break_setting_leaves_work_alone_and_updates_the_current_break() {
    let mut timer = engine();
    let settings = Settings {
        break_minutes: 4,
        ..Settings::default()
    };
    let work = timer.snapshot(100);
    timer.update_settings(settings, 100).unwrap();
    assert_eq!(
        timer.snapshot(100).seconds_remaining,
        work.seconds_remaining
    );
    assert_eq!(timer.snapshot(100).timer_id, work.timer_id);
    timer.control(Control::Skip, None, 101).unwrap();
    assert_eq!(timer.snapshot(101).seconds_remaining, 240);
    timer
        .update_settings(
            Settings {
                break_minutes: 3,
                ..settings
            },
            221,
        )
        .unwrap();
    let updated = timer.snapshot(221);
    assert_eq!(
        (updated.seconds_remaining, updated.duration_seconds),
        (60, 180)
    );
    assert_eq!(updated.prompt, None);
}

#[test]
fn short_and_exactly_allowed_gaps_count_toward_break_activity() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 100).unwrap();
    for (now, idle) in [(100, 0), (120, 0), (140, 20), (150, 30), (159, 0)] {
        timer.observe(now, Some(idle), false);
        assert_eq!(timer.snapshot(now).prompt, None);
    }
    // Keep the reading gap exactly 30 seconds, then continue typing.
    let mut timer = engine();
    timer.control(Control::Skip, None, 100).unwrap();
    for (now, idle) in [(100, 0), (120, 0), (140, 20), (150, 0), (159, 0)] {
        timer.observe(now, Some(idle), false);
        assert_eq!(timer.snapshot(now).prompt, None);
    }
    timer.observe(160, Some(0), false);
    assert_eq!(timer.snapshot(160).prompt, Some(Prompt::BreakActivity));
}

#[test]
fn long_silent_gaps_reset_activity_even_if_no_idle_sample_arrives_between_inputs() {
    let settings = Settings {
        continuous_activity_seconds: 20,
        activity_pause_seconds: 5,
        ..Settings::default()
    };
    let mut timer = Engine::new(settings, 0);
    timer.control(Control::Skip, None, 0).unwrap();
    for now in [0, 4, 8, 20, 24, 28, 32, 36, 39] {
        timer.observe(now, Some(0), false);
        assert_eq!(timer.snapshot(now).prompt, None);
    }
    timer.observe(40, Some(0), false);
    assert_eq!(timer.snapshot(40).prompt, Some(Prompt::BreakActivity));
}

#[test]
fn zero_pause_allowance_still_accepts_continuous_input() {
    let settings = Settings {
        continuous_activity_seconds: 3,
        activity_pause_seconds: 0,
        ..Settings::default()
    };
    let mut timer = Engine::new(settings, 0);
    timer.control(Control::Skip, None, 0).unwrap();
    for now in 0..=5 {
        timer.observe(now, Some(u64::from(now == 2)), false);
        assert_eq!(timer.snapshot(now).prompt, None);
    }
    timer.observe(6, Some(0), false);
    assert_eq!(timer.snapshot(6).prompt, Some(Prompt::BreakActivity));
}

#[test]
fn a_break_can_start_quietly_and_detect_work_after_a_short_initial_pause() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 100).unwrap();
    timer.observe(100, Some(50), false);
    for now in 115..175 {
        timer.observe(now, Some(0), false);
        assert_eq!(timer.snapshot(now).prompt, None);
    }
    timer.observe(175, Some(0), false);
    assert_eq!(timer.snapshot(175).prompt, Some(Prompt::BreakActivity));
}

#[test]
fn continuing_a_break_counts_new_activity_and_keeps_the_original_deadline() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 0).unwrap();
    for now in [0, 20, 40, 60] {
        timer.observe(now, Some(0), false);
    }
    let first = timer.prompt_id();
    assert_eq!(timer.snapshot(60).prompt, Some(Prompt::BreakActivity));
    assert!(timer.act(Action::ContinueBreak, 65));
    for now in [70, 90, 110, 129] {
        timer.observe(now, Some(0), false);
        assert_eq!(timer.snapshot(now).prompt, None);
    }
    timer.observe(130, Some(0), false);
    let repeated = timer.snapshot(130);
    assert_eq!(repeated.prompt, Some(Prompt::BreakActivity));
    assert_eq!(repeated.seconds_remaining, 170);
    assert!(timer.prompt_id() > first);
    timer.observe(300, Some(170), false);
    assert_eq!(timer.snapshot(300).prompt, Some(Prompt::BreakComplete));
}

#[test]
fn return_waits_for_input_and_the_first_no_requires_continuous_work_to_repeat() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 100).unwrap();
    timer.observe(400, Some(200), false);
    let expired = timer.snapshot(400);
    assert!(expired.awaiting_return);
    assert_eq!(expired.prompt, None);
    timer.observe(450, Some(1), false);
    assert_eq!(timer.snapshot(450).prompt, Some(Prompt::BreakComplete));
    assert!(timer.act(Action::NotBack, 451));
    timer.observe(800, Some(351), false);
    assert_eq!(timer.snapshot(800).prompt, None);
    assert!(timer.snapshot(800).awaiting_return);
    for now in [810, 830, 850, 869] {
        timer.observe(now, Some(0), false);
        assert_eq!(timer.snapshot(now).prompt, None);
    }
    timer.observe(870, Some(0), false);
    assert_eq!(timer.snapshot(870).prompt, Some(Prompt::BreakComplete));
    assert!(timer.act(Action::NotBack, 870));
    timer.observe(1000, None, false);
    assert_eq!(timer.snapshot(1000).prompt, None);
    timer.control(Control::ResumeWork, None, 1000).unwrap();
    assert_eq!(timer.snapshot(1000).seconds_remaining, 1500);
}

#[test]
fn clock_only_mode_immediately_asks_at_break_end_and_can_resume_after_no() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 0).unwrap();
    timer.observe(300, None, false);
    assert_eq!(timer.snapshot(300).prompt, Some(Prompt::BreakComplete));
    assert!(timer.act(Action::NotBack, 301));
    timer.observe(600, None, false);
    assert_eq!(timer.snapshot(600).prompt, None);
    timer.control(Control::ResumeWork, None, 600).unwrap();
    assert_eq!(timer.snapshot(600).phase, Phase::Working);
}

#[test]
fn silence_can_be_confirmed_before_the_first_return_question() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 0).unwrap();
    timer.observe(300, Some(300), false);
    assert!(timer.snapshot(300).awaiting_return);
    assert_eq!(timer.snapshot(300).prompt, None);
    timer.control(Control::ResumeWork, None, 301).unwrap();
    assert_eq!(timer.snapshot(301).seconds_remaining, 1500);
}

#[test]
fn the_two_configured_extensions_grant_their_own_durations() {
    let settings = Settings {
        before_break_extension_minutes: 2,
        during_break_extension_minutes: 3,
        ..Settings::default()
    };
    let mut timer = Engine::new(settings, 0);
    assert!(timer.act(Action::Snooze, 1500));
    assert_eq!(timer.snapshot(1500).seconds_remaining, 120);
    timer.observe(1620, None, false);
    assert!(timer.act(Action::TakeBreak, 1620));
    for now in [1620, 1640, 1660, 1680] {
        timer.observe(now, Some(0), false);
    }
    assert!(timer.act(Action::ExtendWork, 1680));
    assert_eq!(timer.snapshot(1680).seconds_remaining, 180);
    timer.observe(1859, None, false);
    assert_eq!(timer.snapshot(1859).prompt, None);
    timer.observe(1860, None, false);
    assert_eq!(timer.snapshot(1860).prompt, Some(Prompt::TakeBreak));
    assert!(timer.act(Action::TakeBreak, 1865));
    assert_eq!(timer.snapshot(1865).seconds_remaining, 300);
}

#[test]
fn reset_restores_each_extension_and_preserves_pause_state() {
    let mut timer = Engine::new(
        Settings {
            before_break_extension_minutes: 2,
            during_break_extension_minutes: 3,
            ..Settings::default()
        },
        0,
    );
    assert!(timer.act(Action::Snooze, 1500));
    timer.control(Control::Reset, None, 1510).unwrap();
    let running = timer.snapshot(1511);
    assert_eq!(running.phase, Phase::Snoozed);
    assert_eq!(running.duration_seconds, 120);
    assert_eq!(running.seconds_remaining, 119);

    timer.control(Control::Skip, None, 1520).unwrap();
    for now in [1520, 1540, 1560, 1580] {
        timer.observe(now, Some(0), false);
    }
    assert!(timer.act(Action::ExtendWork, 1580));
    timer.control(Control::Pause, None, 1590).unwrap();
    timer.control(Control::Reset, None, 1600).unwrap();
    let paused = timer.snapshot(1610);
    assert_eq!(paused.phase, Phase::Snoozed);
    assert!(paused.paused);
    assert_eq!(paused.duration_seconds, 180);
    assert_eq!(paused.seconds_remaining, 180);
}

#[test]
fn pause_freezes_the_clock_and_repeats_only_after_new_activity() {
    let mut timer = engine();
    timer.observe(90, Some(0), false);
    timer.control(Control::Pause, None, 100).unwrap();
    for now in [120, 140, 160, 179] {
        timer.observe(now, Some(0), false);
        assert_eq!(timer.snapshot(now).prompt, None);
    }
    timer.observe(180, Some(0), false);
    assert_eq!(timer.snapshot(180).prompt, Some(Prompt::ResumePaused));
    let first = timer.prompt_id();
    timer.observe(200, Some(0), false);
    assert_eq!(timer.prompt_id(), first);
    assert_eq!(timer.snapshot(200).seconds_remaining, 1400);
    assert!(timer.act(Action::StayPaused, 200));
    for now in [220, 240, 259] {
        timer.observe(now, Some(0), false);
        assert_eq!(timer.snapshot(now).prompt, None);
    }
    timer.observe(260, Some(0), false);
    assert_eq!(timer.snapshot(260).prompt, Some(Prompt::ResumePaused));
    assert!(timer.prompt_id() > first);
    assert_eq!(timer.snapshot(260).seconds_remaining, 1400);
    assert!(timer.act(Action::ResumeTimer, 260));
    assert_eq!(timer.snapshot(261).seconds_remaining, 1399);
}

#[test]
fn a_paused_break_can_reset_or_start_fresh_work() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 0).unwrap();
    timer.control(Control::Pause, None, 100).unwrap();
    timer
        .control(Control::EditRemaining, Some(10), 110)
        .unwrap();
    timer.control(Control::Reset, None, 120).unwrap();
    assert_eq!(timer.snapshot(200).seconds_remaining, 300);
    assert!(timer.snapshot(200).paused);
    for now in [130, 150, 170, 190] {
        timer.observe(now, Some(0), false);
    }
    assert_eq!(timer.snapshot(190).prompt, Some(Prompt::ResumePaused));
    assert!(timer.act(Action::StartWork, 190));
    assert_eq!(timer.snapshot(190).phase, Phase::Working);
    assert_eq!(timer.snapshot(190).seconds_remaining, 1500);
}

#[test]
fn skipping_break_dismisses_activity_and_never_creates_a_return_question() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 0).unwrap();
    for now in [0, 20, 40, 60] {
        timer.observe(now, Some(0), false);
    }
    assert_eq!(timer.snapshot(60).prompt, Some(Prompt::BreakActivity));
    timer.control(Control::Skip, None, 60).unwrap();
    let working = timer.snapshot(60);
    assert_eq!(working.phase, Phase::Working);
    assert_eq!(working.prompt, None);
    assert!(!working.awaiting_return);
    assert_eq!(working.seconds_remaining, 1500);
}

#[test]
fn lock_and_lost_observation_never_credit_continuous_activity() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 0).unwrap();
    timer.observe(0, Some(0), false);
    timer.observe(20, Some(0), false);
    timer.observe(25, None, true);
    assert!(timer.control(Control::Skip, None, 26).is_err());
    timer.observe(120, Some(0), false);
    timer.observe(140, Some(0), false);
    timer.observe(150, None, false);
    for now in [155, 175, 195, 214] {
        timer.observe(now, Some(0), false);
        assert_eq!(timer.snapshot(now).prompt, None);
    }
    timer.observe(215, Some(0), false);
    assert_eq!(timer.snapshot(215).prompt, Some(Prompt::BreakActivity));
}

#[test]
fn choosing_a_break_or_staying_paused_then_leaving_does_not_count_as_work() {
    let settings = Settings {
        continuous_activity_seconds: 5,
        ..Settings::default()
    };
    let mut timer = Engine::new(settings, 0);
    timer.observe(0, Some(0), false);
    timer.control(Control::Skip, None, 0).unwrap();
    timer.observe(10, Some(10), false);
    assert_eq!(timer.snapshot(10).prompt, None);

    timer.control(Control::Pause, None, 20).unwrap();
    timer.observe(20, Some(0), false);
    timer.observe(25, Some(0), false);
    assert_eq!(timer.snapshot(25).prompt, Some(Prompt::ResumePaused));
    assert!(timer.act(Action::StayPaused, 25));
    timer.observe(35, Some(10), false);
    assert_eq!(timer.snapshot(35).prompt, None);
    timer.observe(50, Some(25), false);
    assert_eq!(timer.snapshot(50).prompt, None);
}

#[test]
fn a_trailing_quiet_gap_without_new_input_does_not_complete_the_activity_period() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 0).unwrap();
    for now in [0, 10, 20, 30] {
        timer.observe(now, Some(0), false);
    }
    timer.observe(60, Some(30), false);
    assert_eq!(timer.snapshot(60).prompt, None);
    timer.observe(61, Some(31), false);
    assert_eq!(timer.snapshot(61).prompt, None);
}

#[test]
fn return_uses_an_input_at_or_after_the_actual_break_deadline() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 100).unwrap();
    timer.observe(399, Some(0), false);
    timer.observe(401, Some(2), false);
    assert_eq!(timer.snapshot(401).prompt, None);
    timer.observe(402, Some(1), false);
    assert_eq!(timer.snapshot(402).prompt, Some(Prompt::BreakComplete));
}

#[test]
fn recent_unlock_input_can_trigger_the_return_question_after_a_finished_break() {
    let mut timer = engine();
    timer.control(Control::Skip, None, 100).unwrap();
    timer.observe(400, None, true);
    assert_eq!(timer.snapshot(400).prompt, None);
    timer.observe(410, Some(11), false);
    assert_eq!(timer.snapshot(410).prompt, None);
    timer.observe(420, None, true);
    timer.observe(450, Some(1), false);
    assert_eq!(timer.snapshot(450).prompt, Some(Prompt::BreakComplete));
}
