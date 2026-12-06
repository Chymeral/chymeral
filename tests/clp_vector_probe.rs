//! Run either SDK's vector example against the host transport and scene without a desktop.
//! M27_PROBE is the executable; optional M27_PROBE_ARGS is a JSON array of arguments.
use chymeral::{
    interaction::SceneInteraction,
    program_scene::{ClpSceneCommand, ClpSceneCommandResult, ProgramSceneResources},
    protocol::CapabilitySet,
    resources::TextureStore,
    runtime::{Modifiers, PointerButton, PointerEvent, Vec2},
    scene::{NodeContent, Point, Scene},
    transport::{ClpServer, HostAction, HostCommandResponse},
};
use std::{
    env,
    error::Error,
    process::{Child, Command},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

struct Probe(Child);
impl Drop for Probe {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "requires a built SDK vector example"]
fn sdk_vector_probe() -> Result<(), Box<dyn Error>> {
    run_probe(None)
}

#[test]
#[ignore = "requires a built SDK vector example"]
fn sdk_vector_batch() -> Result<(), Box<dyn Error>> {
    run_probe(Some("--scene-batch"))
}

#[test]
#[ignore = "requires a built SDK vector example"]
fn sdk_vector_overlap() -> Result<(), Box<dyn Error>> {
    run_probe(Some("--overlap"))
}

#[test]
#[ignore = "requires a built SDK vector example"]
fn sdk_stroke_styles() -> Result<(), Box<dyn Error>> {
    run_probe(Some("--stroke-styles"))
}

fn run_probe(mode: Option<&str>) -> Result<(), Box<dyn Error>> {
    let batched = mode == Some("--scene-batch");
    let final_command = if batched { 4 } else { 7 };
    let server = ClpServer::start(CapabilitySet::ALL)?;
    let mut args: Vec<String> =
        serde_json::from_str(&env::var("M27_PROBE_ARGS").unwrap_or_else(|_| "[]".into()))?;
    args.extend(mode.map(String::from));
    let mut child = Probe(
        Command::new(env::var("M27_PROBE")?)
            .args(args)
            .envs(server.environment().variables())
            .spawn()?,
    );
    let mut scene = Scene::new();
    let mut resources = ProgramSceneResources::new(4096);
    let mut textures = TextureStore::new();
    let mut interaction = SceneInteraction::new();
    let mut commands = 0;
    let mut overlap_queries = 0;
    let mut ring_mesh = None;
    let mut original_nodes = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        for action in server.drain_host_actions() {
            match action {
                HostAction::SessionStarted { session_id } => {
                    server.activate_session(session_id, 900, 600, 1.)
                }
                HostAction::Cleanup { session_id } => {
                    resources.cleanup_session(session_id, &mut scene, &mut textures);
                }
                HostAction::Command(request) => {
                    let (id, _, command, response) = request.into_parts();
                    if matches!(
                        command,
                        ClpSceneCommand::IsOverlapping { .. } | ClpSceneCommand::GetOverlaps { .. }
                    ) {
                        overlap_queries += 1;
                    }
                    if batched && commands == 3 {
                        assert!(
                            matches!(&command, ClpSceneCommand::SceneBatch { operations } if operations.len() == 2)
                        );
                    }
                    let result = resources.execute_clp(id, command, &mut scene, &mut textures)?;
                    if mode == Some("--stroke-styles")
                        && let ClpSceneCommandResult::Overlaps(hits) = &result
                    {
                        let marker = scene
                            .paint_order()
                            .into_iter()
                            .find(|&n| scene.node(n).unwrap().properties().input_passthrough)
                            .expect("missing sampling rectangle");
                        let rect = scene.world_bounds(marker)?;
                        let center = Point::new(
                            rect.x() + rect.width() / 2.,
                            rect.y() + rect.height() / 2.,
                        )?;
                        let target = scene
                            .hit_test(center)?
                            .and_then(|n| resources.node_handle_for_session(id, n));
                        assert_eq!(
                            hits,
                            &target.into_iter().collect::<Vec<_>>(),
                            "pointer and overlap disagree at {center:?}"
                        );
                    }
                    response.send(HostCommandResponse::Success(result))?;
                    for event in resources.drain_overlap_events() {
                        server.broadcast_scene_event(&event, |s, n| {
                            resources.node_handle_for_session(s, n)
                        });
                    }
                    commands += 1;
                    if (mode.is_some() && !batched) || commands < 3 {
                        continue;
                    }
                    let nodes = scene.paint_order();
                    assert_eq!(nodes.len(), 3);
                    let NodeContent::Path(ring) = scene.node(nodes[1]).unwrap().content() else {
                        panic!("missing ring")
                    };
                    if commands == 3 {
                        original_nodes = nodes.clone();
                    }
                    assert_eq!(
                        nodes, original_nodes,
                        "updates must preserve node identities and order"
                    );
                    let clicks = match commands {
                        3 => {
                            ring_mesh = Some(Arc::clone(&ring.vertices));
                            // The hole exposes the backdrop; a point on the outer band selects the ring.
                            vec![(140., 140., nodes[0]), (190., 140., nodes[1])]
                        }
                        4 if !batched => {
                            assert!(Arc::ptr_eq(ring_mesh.as_ref().unwrap(), &ring.vertices));
                            assert_eq!(
                                scene.node(nodes[1]).unwrap().properties().transform.x(),
                                165.
                            );
                            assert_eq!(scene.hit_test(Point::new(165., 140.)?)?, Some(nodes[0]));
                            assert_eq!(scene.hit_test(Point::new(325., 160.)?)?, Some(nodes[0]));
                            Vec::new()
                        }
                        5 => {
                            assert!(!Arc::ptr_eq(ring_mesh.as_ref().unwrap(), &ring.vertices));
                            assert_eq!(ring.color(), [38, 211, 176, 255]);
                            assert_eq!(scene.hit_test(Point::new(189., 140.)?)?, Some(nodes[1]));
                            assert_eq!(scene.hit_test(Point::new(165., 140.)?)?, Some(nodes[0]));
                            ring_mesh = Some(Arc::clone(&ring.vertices));
                            Vec::new()
                        }
                        6 => {
                            assert!(Arc::ptr_eq(ring_mesh.as_ref().unwrap(), &ring.vertices));
                            assert_eq!(ring.color(), [223, 80, 108, 255]);
                            Vec::new()
                        }
                        n if n == final_command => {
                            assert_eq!(
                                scene.node(nodes[1]).unwrap().properties().transform.x(),
                                165.
                            );
                            assert_eq!(ring.color(), [223, 80, 108, 255]);
                            assert_eq!(scene.hit_test(Point::new(189., 140.)?)?, Some(nodes[1]));
                            assert_eq!(scene.hit_test(Point::new(165., 140.)?)?, Some(nodes[0]));
                            let NodeContent::Path(curve) = scene.node(nodes[2]).unwrap().content()
                            else {
                                panic!("missing curve")
                            };
                            assert_eq!(curve.color(), [85, 160, 255, 255]);
                            assert_eq!(scene.hit_test(Point::new(325., 140.)?)?, Some(nodes[0]));
                            // This point is within the widened stroke, outside a 12px stroke.
                            assert_eq!(scene.hit_test(Point::new(325., 187.)?)?, Some(nodes[2]));
                            vec![(325., 175., nodes[2])]
                        }
                        _ => panic!("unexpected probe command"),
                    };
                    for (x, y, expected) in clicks {
                        assert_eq!(scene.hit_test(Point::new(x, y)?)?, Some(expected));
                        let position = Vec2 { x, y };
                        let modifiers = Modifiers::default();
                        for input in [
                            PointerEvent::Press {
                                position,
                                modifiers,
                                button: PointerButton::Primary,
                            },
                            PointerEvent::Release {
                                position,
                                modifiers,
                                button: PointerButton::Primary,
                            },
                        ] {
                            for event in interaction.route_pointer(&scene, &input)? {
                                server.broadcast_scene_event(&event, |s, n| {
                                    resources.node_handle_for_session(s, n)
                                });
                            }
                        }
                    }
                }
            }
        }
        if let Some(status) = child.0.try_wait()? {
            assert!(status.success());
            if scene.is_empty() {
                break;
            }
        }
        if Instant::now() > deadline {
            return Err(format!("probe timed out after {commands} scene commands").into());
        }
        thread::sleep(Duration::from_millis(5));
    }
    if mode == Some("--stroke-styles") {
        assert_eq!(overlap_queries, 22);
    } else if mode == Some("--overlap") {
        assert!(
            overlap_queries > 0,
            "client did not exercise overlap queries"
        );
    } else {
        assert_eq!(commands, final_command);
    }
    Ok(())
}
