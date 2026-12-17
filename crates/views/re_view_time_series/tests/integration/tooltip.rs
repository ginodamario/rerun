use re_log_types::{TimePoint, Timeline};
use re_sdk_types::archetypes::{Measurements, Scalars, SeriesLines};
use re_sdk_types::blueprint::{
    archetypes::{PlotInteraction, PlotLegend, ViewBlueprint as ViewBlueprintArchetype},
    components::{Enabled, TooltipMode},
};
use re_test_context::TestContext;
use re_test_context::external::egui_kittest::{SnapshotResults, kittest::Queryable as _};
use re_test_viewport::TestContextExt as _;
use re_view_time_series::TimeSeriesView;
use re_viewer_context::{BlueprintContext as _, ViewClass as _, ViewId};
use re_viewport_blueprint::{ViewBlueprint, ViewProperty};

#[test]
fn test_tooltips() {
    let mut snapshot_results = SnapshotResults::new();

    for tooltip_mode in [TooltipMode::Nearest, TooltipMode::All] {
        test_tooltip_mode(tooltip_mode, &mut snapshot_results);
    }
}

/// With the view's tooltips turned off, hovering a series shows no tooltip.
#[test]
fn test_tooltips_disabled() {
    let (test_context, view_id) = setup_series(TooltipMode::All, Some(false));

    assert!(
        !shows_tooltip(&test_context, view_id),
        "the view should show no tooltip when its tooltips are off"
    );
}

/// A view fallback of false turns off the tooltips of views that don't set them.
/// Views that turn them on in their blueprint still show them.
#[test]
fn test_tooltips_fallback_disabled() {
    for (tooltips, expect_tooltip) in [(None, false), (Some(true), true)] {
        let (mut test_context, view_id) = setup_series(TooltipMode::All, tooltips);
        test_context
            .component_fallback_registry
            .register_view_fallback_provider(
                TimeSeriesView::identifier(),
                ViewBlueprintArchetype::descriptor_tooltips().component,
                |_| Enabled::from(false),
            );

        assert_eq!(
            shows_tooltip(&test_context, view_id),
            expect_tooltip,
            "unexpected tooltip with `tooltips` set to {tooltips:?}"
        );
    }
}

/// Hovers the series and returns whether the shared tooltip is shown.
fn shows_tooltip(test_context: &TestContext, view_id: ViewId) -> bool {
    let size = egui::vec2(500.0, 300.0);
    let mut harness = test_context
        .setup_kittest_for_rendering_ui(size)
        .build_ui(|ui| test_context.run_with_single_view(ui, view_id));

    harness.hover_at(egui::pos2(size.x * 0.43, size.y * 0.51));
    harness.run();

    harness.query_by_label_contains("… and 2 more").is_some()
}

fn test_tooltip_mode(tooltip_mode: TooltipMode, snapshot_results: &mut SnapshotResults) {
    let (mut test_context, view_id) = setup_series(tooltip_mode, None);

    let (snapshot_name, fixed_precision_label) = match tooltip_mode {
        TooltipMode::Nearest => ("tooltip_nearest", "series_05 5.00 Pa"),
        TooltipMode::All => ("tooltip_all", "series_00 0.00"),
        TooltipMode::TimeCursor => unreachable!("this fixture tests mouse hover"),
    };
    let size = egui::vec2(500.0, 300.0);
    for decimals in [None, Some(2)] {
        test_context.app_options.time_series_tooltip_decimals = decimals;
        let mut harness = test_context
            .setup_kittest_for_rendering_ui(size)
            .build_ui(|ui| test_context.run_with_single_view(ui, view_id));

        harness.hover_at(egui::pos2(size.x * 0.43, size.y * 0.51));
        harness.run();

        if decimals.is_some() {
            harness.get_by_label(fixed_precision_label);
        } else {
            snapshot_results.add(harness.try_snapshot(snapshot_name));
        }

        let omitted_series_label = harness.query_by_label_contains("… and 2 more");
        match tooltip_mode {
            TooltipMode::Nearest => {
                assert!(
                    omitted_series_label.is_none(),
                    "the nearest tooltip should only show the hovered series"
                );
            }
            TooltipMode::All => assert!(
                omitted_series_label.is_some(),
                "the shared tooltip should cap its visible rows and report omitted series"
            ),
            TooltipMode::TimeCursor => unreachable!("this fixture tests mouse hover"),
        }
    }
}

/// Logs the series and adds a time series view with the legend hidden.
fn setup_series(tooltip_mode: TooltipMode, tooltips: Option<bool>) -> (TestContext, ViewId) {
    let mut test_context = TestContext::new_with_view_class::<TimeSeriesView>();
    test_context.app_options.show_panel_data_tooltips = false;
    let timeline = test_context
        .active_timeline()
        .expect("test context should have an active timeline");

    for series_index in 0..12 {
        let entity_path = format!("plots/series_{series_index:02}");
        let is_measurement = matches!(series_index, 5 | 11);
        if is_measurement {
            test_context.log_entity(entity_path.as_str(), |builder| {
                builder.with_archetype_auto_row(
                    TimePoint::STATIC,
                    &re_sdk_types::archetypes::Measurements::update_fields()
                        .with_names([format!("series_{series_index:02}")]),
                )
            });
        } else {
            test_context.log_entity(entity_path.as_str(), |builder| {
                builder.with_archetype_auto_row(
                    TimePoint::STATIC,
                    &re_sdk_types::archetypes::SeriesLines::new()
                        .with_names([format!("series_{series_index:02}")]),
                )
            });
        }

        for time in 0..=10 {
            test_context.log_entity(entity_path.as_str(), |builder| {
                if is_measurement {
                    builder.with_archetype_auto_row(
                        [(timeline, time)],
                        &re_sdk_types::archetypes::Measurements::new([series_index as f64])
                            .with_units(["Pa"]),
                    )
                } else {
                    builder.with_archetype_auto_row(
                        [(timeline, time)],
                        &re_sdk_types::archetypes::Scalars::single(series_index as f64),
                    )
                }
            });
        }
    }

    let view_id = test_context.setup_viewport_blueprint(|ctx, blueprint| {
        let mut view = ViewBlueprint::new_with_root_wildcard(TimeSeriesView::identifier());
        view.tooltips = tooltips;
        let interaction = ViewProperty::from_archetype_for_view::<PlotInteraction>(ctx, view.id);
        ctx.save_blueprint_archetype(
            interaction.blueprint_store_path,
            &PlotInteraction::new().with_tooltip_mode(tooltip_mode),
        );

        // Disable legend.
        let legend = ViewProperty::from_archetype_for_view::<PlotLegend>(ctx, view.id);
        ctx.save_blueprint_archetype(
            legend.blueprint_store_path,
            &PlotLegend::new().with_visible(false),
        );
        blueprint.add_view_at_root(view)
    });

    (test_context, view_id)
}

#[test]
fn test_time_cursor_values_follow_timeline() {
    let mut test_context = TestContext::new_with_view_class::<TimeSeriesView>();
    test_context.app_options.show_panel_data_tooltips = false;
    test_context.app_options.time_series_tooltip_decimals = Some(0);
    let timeline = Timeline::log_tick();

    test_context.log_entity("speed", |builder| {
        builder
            .with_archetype_auto_row(TimePoint::STATIC, &SeriesLines::new().with_names(["Speed"]))
    });
    test_context.log_entity("pressure", |builder| {
        builder.with_archetype_auto_row(
            TimePoint::STATIC,
            &Measurements::update_fields().with_names(["Pressure"]),
        )
    });
    for time in [0_i64, 10] {
        test_context.log_entity("speed", |builder| {
            builder.with_archetype_auto_row([(timeline, time)], &Scalars::single(time as f64))
        });
        test_context.log_entity("pressure", |builder| {
            builder.with_archetype_auto_row(
                [(timeline, time)],
                &Measurements::new([19.625 - time as f64]).with_units(["Pa"]),
            )
        });
    }
    test_context.set_active_timeline(*timeline.name());
    test_context.set_time(3_i64);

    let view_id = test_context.setup_viewport_blueprint(|_ctx, blueprint| {
        blueprint.add_view_at_root(ViewBlueprint::new_with_root_wildcard(
            TimeSeriesView::identifier(),
        ))
    });
    let size = egui::vec2(500.0, 300.0);
    let mut harness = test_context
        .setup_kittest_for_rendering_ui(size)
        .build_ui(|ui| test_context.run_with_single_view(ui, view_id));

    harness.hover_at(egui::pos2(size.x * 0.75, size.y * 0.5));
    harness.run();
    harness.get_by_label("#3");
    harness.get_by_label("Speed 3");
    harness.get_by_label("Pressure 17 Pa");

    harness.remove_cursor();
    test_context.set_time(8_i64);
    harness.run();
    harness.get_by_label("#8");
    harness.get_by_label("Speed 8");
    harness.get_by_label("Pressure 12 Pa");

    let mut snapshots = SnapshotResults::new();
    snapshots.add(harness.try_snapshot("time_cursor_values"));

    // Drag the plot's time cursor from #8 to #4.
    let drag_start = egui::pos2(400.0, 145.0);
    let drag_end = egui::pos2(215.0, 145.0);
    harness.hover_at(drag_start);
    harness.run();
    harness.drag_at(drag_start);
    harness.run();
    harness.hover_at(drag_end);
    harness.run();
    harness.drop_at(drag_end);
    harness.run();
    harness.get_by_label("#4");
    harness.get_by_label("Speed 4");
}

/// Changing the width of live values must not discard the whole viewer's input pass.
#[test]
fn playback_readout_changes_width_in_one_pass() {
    use re_sdk_types::blueprint::components::PlayState;
    use re_viewer_context::TimeControlCommand;

    let mut ctx = TestContext::new_with_view_class::<TimeSeriesView>();
    let timeline = Timeline::log_tick();
    for (tick, value) in [(0, 0.0), (1, 1.0), (2, -1234.0), (3, 2.0), (4, 0.0)] {
        ctx.log_entity("speed", |b| {
            b.with_archetype_auto_row([(timeline, tick)], &Scalars::single(value))
        });
    }
    ctx.set_active_timeline(*timeline.name());
    ctx.send_time_commands(
        ctx.active_store_id(),
        [TimeControlCommand::SetPlayState(PlayState::Playing)],
    );
    ctx.set_time(1_i64);
    let view_id = ctx.setup_viewport_blueprint(|_, blueprint| {
        blueprint.add_view_at_root(ViewBlueprint::new_with_root_wildcard(
            TimeSeriesView::identifier(),
        ))
    });
    let mut harness = ctx
        .setup_kittest_for_rendering_ui(egui::vec2(500.0, 300.0))
        .build_ui(|ui| ctx.run_with_single_view(ui, view_id));
    harness.run();
    for tick in [2_i64, 3] {
        ctx.set_time(tick);
        harness.step();
        harness.get_by_label(&format!("#{tick}"));
        assert_eq!(harness.output().platform_output.num_completed_passes, 1);
    }
}

#[test]
fn shared_reference_survives_drag_and_offscreen_comparison() {
    use re_sdk_types::blueprint::archetypes::TimeAxis;
    use re_sdk_types::blueprint::components::LinkAxis;
    use re_sdk_types::encodings::{TimeRange, TimeRangeBoundary};
    use re_viewer_context::TimeControlCommand;

    let mut ctx = TestContext::new_with_view_class::<TimeSeriesView>();
    ctx.app_options.time_series_tooltip_decimals = Some(0);
    let timeline = Timeline::log_tick();
    for time in (0..=100_i64).step_by(10) {
        ctx.log_entity("speed", |b| {
            b.with_archetype_auto_row([(timeline, time)], &Scalars::single(time as f64))
        });
        if time >= 60 {
            ctx.log_entity("pressure", |b| {
                b.with_archetype_auto_row(
                    [(timeline, time)],
                    &Measurements::new([5.0]).with_units(["Pa"]),
                )
            });
        }
    }
    ctx.log_entity("speed", |b| {
        b.with_archetype_auto_row(TimePoint::STATIC, &SeriesLines::new().with_names(["Speed"]))
    });
    ctx.log_entity("pressure", |b| {
        b.with_archetype_auto_row(
            TimePoint::STATIC,
            &Measurements::update_fields().with_names(["Pressure"]),
        )
    });
    ctx.set_active_timeline(*timeline.name());
    ctx.set_time(80_i64);
    let [overview, zoomed, aggregated] = ctx.setup_viewport_blueprint(|viewer, blueprint| {
        [(0, 100), (70, 90), (0, 1_000_000)].map(|(start, end)| {
            let view = ViewBlueprint::new_with_root_wildcard(TimeSeriesView::identifier());
            let axis = ViewProperty::from_archetype_for_view::<TimeAxis>(viewer, view.id);
            viewer.save_blueprint_archetype(
                axis.blueprint_store_path,
                &TimeAxis::new()
                    .with_link(LinkAxis::Independent)
                    .with_view_range(TimeRange {
                        start: TimeRangeBoundary::Absolute(start.into()),
                        end: TimeRangeBoundary::Absolute(end.into()),
                    }),
            );
            blueprint.add_view_at_root(view)
        })
    });
    ctx.send_time_commands(
        ctx.active_store_id(),
        [TimeControlCommand::SetReferenceTime {
            timeline: *timeline.name(),
            time: Some(re_log_types::TimeInt::new_temporal(80)),
        }],
    );
    ctx.handle_system_commands(&egui::Context::default());

    let view = std::cell::Cell::new(overview);
    let mut harness = ctx
        .setup_kittest_for_rendering_ui([600.0, 300.0])
        .with_max_steps(10) // Switching zoom levels recomputes aggregation and axis bounds.
        .build_ui(|ui| ctx.run_with_single_view(ui, view.get()));
    harness.run();
    harness.get_by_label("Speed 80  (Δ 0)");
    let handle = harness.get_by_label("Reference cursor").rect().center();
    let destination = egui::pos2(145.0, handle.y);
    harness.hover_at(handle);
    harness.drag_at(handle);
    harness.run();
    harness.hover_at(destination);
    harness.run();
    harness.drop_at(destination);
    harness.run();
    let reference = ctx.run_once_in_egui_central_panel(|viewer, _ui| {
        assert_eq!(
            viewer.time_ctrl.time_i64(),
            Some(80),
            "dragging the diamond must leave the playback cursor fixed"
        );
        viewer
            .time_ctrl
            .reference_time()
            .expect("reference still pinned")
            .as_i64()
    });
    assert!(
        (5..30).contains(&reference),
        "dragged reference at {reference}"
    );

    harness.remove_cursor();
    harness.run();
    harness.snapshot("shared_reference_cursor");

    view.set(zoomed);
    harness.run();
    assert!(harness.query_by_label("Reference cursor").is_none());
    harness.get_by_label(&format!("#80  (Δt +{} ticks)", 80 - reference));
    harness.get_by_label(&format!("Speed 80  (Δ +{})", 80 - reference));
    harness.get_by_label("Pressure 5 Pa  (Δ —)");

    ctx.set_time(2_i64);
    harness.run();
    harness.get_by_label(&format!("#2  (Δt {} ticks)", 2 - reference));
    harness.get_by_label(&format!("Speed 2  (Δ {})", 2 - reference));

    // All samples fit within one pixel here. Measurements still use the original values.
    view.set(aggregated);
    harness.run();
    harness.get_by_label(&format!("Speed 2  (Δ {})", 2 - reference));
}
