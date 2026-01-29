use bevy::prelude::*;
use bevy::window::{WindowResolution, CursorGrabMode, CursorOptions};
use bevy::input::mouse::MouseMotion;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::render::renderer::RenderAdapterInfo;
use bevy::tasks::{AsyncComputeTaskPool, Task};
use std::path::PathBuf;
use bevy_gaussian_splatting::{
    CloudSettings,
    GaussianCamera,
    GaussianSplattingPlugin,
    PlanarGaussian3dHandle,
};

#[derive(Component)]
struct DebugText;

#[derive(Component)]
struct GaussianSplat;

#[derive(Component)]
struct ReferenceCube;

#[derive(Component)]
struct CoordinateAxis(Vec3);

#[derive(Component)]
struct ToggleCubeButton;

#[derive(Component)]
struct LoadPlyButton;

#[derive(Component)]
struct FilePickerTask(Task<Option<PathBuf>>);

#[derive(Resource, Default)]
struct LoadedPlyPath(Option<String>);

#[derive(Resource)]
struct MouseLookEnabled(bool);

impl Default for MouseLookEnabled {
    fn default() -> Self {
        Self(true)
    }
}

#[derive(Resource, Default)]
struct ModelRotation {
    pitch: f32,  // X axis
    yaw: f32,    // Y axis  
    roll: f32,   // Z axis
}

#[derive(Component)]
struct GizmoAxis {
    axis: Vec3,
}

#[derive(Component)]
struct RotateButton {
    axis: Vec3, // Which axis to rotate around
    direction: f32, // +1 or -1 for direction
}

#[derive(Component)]
struct ToggleMouseLookButton;

#[derive(Component)]
struct MouseLookStatusText;

#[derive(Component)]
struct OrbitCamera {
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub target: Vec3,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Gaussian Splatting Demo".to_string(),
                resolution: WindowResolution::new(1280, 720),
                ..default()
            }),
            primary_cursor_options: Some(CursorOptions {
                grab_mode: CursorGrabMode::Locked,
                visible: false,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(GaussianSplattingPlugin)
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .init_resource::<LoadedPlyPath>()
        .init_resource::<MouseLookEnabled>()
        .init_resource::<ModelRotation>()
        .add_systems(Startup, (setup, setup_ui, setup_gizmo_camera))
        .add_systems(Update, (orbit_camera_controller, toggle_cursor_lock, update_debug_ui, handle_cube_toggle, handle_load_ply_button, poll_file_picker, handle_ply_loading, update_gizmo_camera, handle_gizmo_click, handle_rotate_button, handle_toggle_mouse_look, apply_model_rotation))
        .run();
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let splat_position = Vec3::new(0.0, 0.0, 0.0);
    
    // Spawn the gaussian cloud with Transform for rotation
    commands.spawn((
        PlanarGaussian3dHandle(asset_server.load("go_trimmed.ply")),
        CloudSettings {
            global_scale: 1.0,
            ..default()
        },
        Transform::default(),
        GaussianSplat,
    ));

    // Add a reference cube at the origin
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.5, 0.5, 0.5))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.0, 0.0),
            emissive: LinearRgba::rgb(2.0, 0.0, 0.0),
            ..default()
        })),
        Transform::from_translation(splat_position),
        ReferenceCube,
    ));

    // Add coordinate axes for reference
    // X axis - Red
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(2.0, 0.05, 0.05))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.0, 0.0),
            emissive: LinearRgba::rgb(1.0, 0.0, 0.0),
            ..default()
        })),
        Transform::from_translation(Vec3::new(1.0, 0.0, 0.0)),
        CoordinateAxis(Vec3::X),
    ));
    
    // Y axis - Green
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.05, 2.0, 0.05))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.0, 1.0, 0.0),
            emissive: LinearRgba::rgb(0.0, 1.0, 0.0),
            ..default()
        })),
        Transform::from_translation(Vec3::new(0.0, 1.0, 0.0)),
        CoordinateAxis(Vec3::Y),
    ));
    
    // Z axis - Blue
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.05, 0.05, 2.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.0, 0.0, 1.0),
            emissive: LinearRgba::rgb(0.0, 0.0, 1.0),
            ..default()
        })),
        Transform::from_translation(Vec3::new(0.0, 0.0, 1.0)),
        CoordinateAxis(Vec3::Z),
    ));

    // Add orbit camera with GaussianCamera for splat rendering
    let camera_distance = 5.0;
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(Vec3::new(0.0, 1.0, camera_distance))
            .looking_at(splat_position, Vec3::Y),
        Tonemapping::None,
        GaussianCamera::default(),
        OrbitCamera {
            distance: camera_distance,
            yaw: 0.0,
            pitch: 0.2,
            target: splat_position,
        },
    ));

    // Add a light to help see the scene
    commands.spawn((
        DirectionalLight {
            illuminance: 10000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.5, 0.5, 0.0)),
    ));
    
    info!("Setup complete - loading gaussian splat from assets");
}

fn setup_ui(mut commands: Commands) {
    // UI root container in the top right
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(10.0),
            top: Val::Px(10.0),
            padding: UiRect::all(Val::Px(10.0)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(10.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
    )).with_children(|parent| {
        // Debug text
        parent.spawn((
            Text::new("Camera: (0.0, 0.0, 0.0)\nTarget: (0.0, 0.0, 0.0)"),
            TextFont {
                font_size: 14.0,
                ..default()
            },
            TextColor(Color::srgb(1.0, 1.0, 1.0)),
            DebugText,
        ));
        
        // Toggle helpers button
        parent.spawn((
            Button,
            Node {
                padding: UiRect::all(Val::Px(8.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.15, 0.15, 0.15)),
            ToggleCubeButton,
        )).with_children(|button| {
            button.spawn((
                Text::new("Toggle Helpers"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.9, 0.9, 0.9)),
            ));
        });
        
        // Load PLY button
        parent.spawn((
            Button,
            Node {
                padding: UiRect::all(Val::Px(8.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.15, 0.4, 0.15)),
            LoadPlyButton,
        )).with_children(|button| {
            button.spawn((
                Text::new("Load PLY File"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.9, 0.9, 0.9)),
            ));
        });
        
        // Toggle Mouse Look button
        parent.spawn((
            Button,
            Node {
                padding: UiRect::all(Val::Px(8.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.4, 0.15, 0.4)),
            ToggleMouseLookButton,
        )).with_children(|button| {
            button.spawn((
                Text::new("Mouse Look: ON"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.9, 0.9, 0.9)),
                MouseLookStatusText,
            ));
        });
    });
}

fn update_debug_ui(
    mut text_query: Query<&mut Text, With<DebugText>>,
    camera_query: Query<(&Transform, &OrbitCamera), With<Camera3d>>,
    splat_query: Query<&Transform, With<GaussianSplat>>,
    asset_server: Res<AssetServer>,
    handles: Query<&PlanarGaussian3dHandle, With<GaussianSplat>>,
    diagnostics: Res<DiagnosticsStore>,
    adapter_info: Res<RenderAdapterInfo>,
) {
    let Ok(mut text) = text_query.single_mut() else { return; };
    let Ok((camera_transform, orbit)) = camera_query.single() else { return; };
    
    let camera_pos = camera_transform.translation;
    let _splat_pos = splat_query.single()
        .map(|t| t.translation)
        .unwrap_or(Vec3::ZERO);
    
    // Get FPS
    let fps = diagnostics
        .get(&bevy::diagnostic::FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    
    // Check asset loading state
    let mut load_state = "Unknown";
    if let Ok(handle) = handles.single() {
        use bevy::asset::LoadState;
        match asset_server.get_load_state(&handle.0) {
            Some(LoadState::NotLoaded) => load_state = "Not Loaded",
            Some(LoadState::Loading) => load_state = "Loading...",
            Some(LoadState::Loaded) => load_state = "Loaded",
            Some(LoadState::Failed(_)) => load_state = "Failed",
            None => load_state = "Unknown",
        }
    }
    
    text.0 = format!(
        "GPU: {}\nFPS: {:.0}\n\nCamera: ({:.2}, {:.2}, {:.2})\nTarget: ({:.2}, {:.2}, {:.2})\nDistance: {:.2}\nAsset: {}\n\nControls:\nMouse - Look around\nWASD - Move\nQ/E - Zoom\nSpace/Shift - Up/Down\nEsc - Release cursor",
        adapter_info.name,
        fps,
        camera_pos.x, camera_pos.y, camera_pos.z,
        orbit.target.x, orbit.target.y, orbit.target.z,
        orbit.distance,
        load_state
    );
}

// Orbit camera controller with mouse (FPS-style controls)
#[allow(deprecated)]
fn orbit_camera_controller(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut mouse_motion: EventReader<MouseMotion>,
    mut camera_query: Query<(&mut Transform, &mut OrbitCamera), With<Camera3d>>,
    time: Res<Time>,
    mouse_look: Res<MouseLookEnabled>,
    cursor_query: Query<&CursorOptions>,
) {
    let Ok((mut transform, mut orbit)) = camera_query.single_mut() else {
        return;
    };
    
    // Check if cursor is visible (UI mode) - don't rotate if so
    let cursor_visible = cursor_query.single().map(|c| c.visible).unwrap_or(false);
    
    // Mouse rotation (only when mouse look is enabled and cursor not visible)
    if mouse_look.0 && !cursor_visible {
        for motion in mouse_motion.read() {
            orbit.yaw -= motion.delta.x * 0.003;
            orbit.pitch -= motion.delta.y * 0.003;
            // Allow nearly full pitch rotation for viewing upside-down models
            orbit.pitch = orbit.pitch.clamp(-std::f32::consts::FRAC_PI_2 + 0.01, std::f32::consts::FRAC_PI_2 - 0.01);
        }
    }
    
    // Zoom with Q/E
    if keyboard.pressed(KeyCode::KeyQ) {
        orbit.distance -= 5.0 * time.delta_secs();
    }
    if keyboard.pressed(KeyCode::KeyE) {
        orbit.distance += 5.0 * time.delta_secs();
    }
    orbit.distance = orbit.distance.clamp(0.5, 50.0);
    
    // Calculate forward and right vectors based on yaw (ignore pitch for movement)
    let forward = Vec3::new(-orbit.yaw.sin(), 0.0, -orbit.yaw.cos()).normalize();
    let right = Vec3::new(orbit.yaw.cos(), 0.0, -orbit.yaw.sin()).normalize();
    
    // WASD to move target (corrected directions)
    let speed = 2.0 * time.delta_secs();
    if keyboard.pressed(KeyCode::KeyW) {
        orbit.target += forward * speed; // Forward
    }
    if keyboard.pressed(KeyCode::KeyS) {
        orbit.target -= forward * speed; // Backward
    }
    if keyboard.pressed(KeyCode::KeyA) {
        orbit.target -= right * speed; // Left
    }
    if keyboard.pressed(KeyCode::KeyD) {
        orbit.target += right * speed; // Right
    }
    if keyboard.pressed(KeyCode::Space) {
        orbit.target.y += speed; // Up
    }
    if keyboard.pressed(KeyCode::ShiftLeft) {
        orbit.target.y -= speed; // Down
    }
    
    // Update camera position based on orbit
    let x = orbit.distance * orbit.pitch.cos() * orbit.yaw.sin();
    let y = orbit.distance * orbit.pitch.sin();
    let z = orbit.distance * orbit.pitch.cos() * orbit.yaw.cos();
    
    transform.translation = orbit.target + Vec3::new(x, y, z);
    transform.look_at(orbit.target, Vec3::Y);
}

fn toggle_cursor_lock(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut cursor_query: Query<&mut CursorOptions>,
) {
    let Ok(mut cursor) = cursor_query.single_mut() else { return; };
    
    // Press Escape to release cursor
    if keyboard.just_pressed(KeyCode::Escape) {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
    
    // Click to re-grab cursor
    if mouse_buttons.just_pressed(MouseButton::Left) && cursor.visible {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

fn handle_cube_toggle(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<ToggleCubeButton>)
    >,
    mut cube_query: Query<&mut Visibility, With<ReferenceCube>>,
    mut axes_query: Query<&mut Visibility, (With<CoordinateAxis>, Without<ReferenceCube>)>,
) {
    for (interaction, mut color) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.35, 0.35, 0.35));
                // Toggle cube visibility
                if let Ok(mut visibility) = cube_query.single_mut() {
                    *visibility = match *visibility {
                        Visibility::Hidden => Visibility::Visible,
                        _ => Visibility::Hidden,
                    };
                }
                // Toggle axes visibility
                for mut visibility in &mut axes_query {
                    *visibility = match *visibility {
                        Visibility::Hidden => Visibility::Visible,
                        _ => Visibility::Hidden,
                    };
                }
            }
            Interaction::Hovered => {
                *color = BackgroundColor(Color::srgb(0.25, 0.25, 0.25));
            }
            Interaction::None => {
                *color = BackgroundColor(Color::srgb(0.15, 0.15, 0.15));
            }
        }
    }
}

fn handle_load_ply_button(
    mut commands: Commands,
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<LoadPlyButton>)
    >,
    mut cursor_query: Query<&mut CursorOptions>,
    existing_task: Query<Entity, With<FilePickerTask>>,
) {
    for (interaction, mut color) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.2, 0.5, 0.2));
                
                // Don't spawn another task if one is already running
                if existing_task.iter().next().is_some() {
                    return;
                }
                
                // Release cursor so user can interact with file dialog
                if let Ok(mut cursor) = cursor_query.single_mut() {
                    cursor.grab_mode = CursorGrabMode::None;
                    cursor.visible = true;
                }
                
                // Spawn async task for file picker
                let thread_pool = AsyncComputeTaskPool::get();
                let task = thread_pool.spawn(async move {
                    let file = rfd::FileDialog::new()
                        .add_filter("PLY files", &["ply"])
                        .set_title("Select a Gaussian Splat PLY file")
                        .pick_file();
                    file
                });
                
                commands.spawn(FilePickerTask(task));
            }
            Interaction::Hovered => {
                *color = BackgroundColor(Color::srgb(0.2, 0.5, 0.2));
            }
            Interaction::None => {
                *color = BackgroundColor(Color::srgb(0.15, 0.4, 0.15));
            }
        }
    }
}

fn poll_file_picker(
    mut commands: Commands,
    mut tasks: Query<(Entity, &mut FilePickerTask)>,
    mut loaded_path: ResMut<LoadedPlyPath>,
) {
    for (entity, mut task) in &mut tasks {
        if let Some(result) = bevy::tasks::block_on(futures_lite::future::poll_once(&mut task.0)) {
            // Task completed, despawn it
            commands.entity(entity).despawn();
            
            if let Some(path) = result {
                info!("Selected PLY file: {:?}", path);
                let path_str: String = path.to_string_lossy().to_string();
                loaded_path.0 = Some(path_str);
            }
        }
    }
}

fn handle_ply_loading(
    mut commands: Commands,
    mut loaded_path: ResMut<LoadedPlyPath>,
    asset_server: Res<AssetServer>,
    existing_splats: Query<Entity, With<GaussianSplat>>,
) {
    if let Some(path) = loaded_path.0.take() {
        // Despawn existing gaussian splat
        for entity in &existing_splats {
            commands.entity(entity).despawn();
        }
        
        // Load the new PLY file
        info!("Loading new gaussian splat from: {}", path);
        
        // Try to convert absolute path to relative path from assets folder
        let assets_marker = "/assets/";
        let load_path = if let Some(idx) = path.find(assets_marker) {
            // Path contains /assets/, extract relative path
            path[idx + assets_marker.len()..].to_string()
        } else {
            // Not in assets folder, try to use as-is (may fail)
            path
        };
        
        info!("Using asset path: {}", load_path);
        
        commands.spawn((
            PlanarGaussian3dHandle(asset_server.load(load_path)),
            CloudSettings {
                global_scale: 1.0,
                ..default()
            },
            Transform::default(),
            GaussianSplat,
        ));
    }
}

fn setup_gizmo_camera(mut commands: Commands) {
    // Create UI-based gizmo in the upper left corner
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(10.0),
            width: Val::Px(140.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexStart,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(5.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.1, 0.1, 0.1, 0.9)),
    )).with_children(|parent| {
        // Title
        parent.spawn((
            Text::new("View"),
            TextFont { font_size: 12.0, ..default() },
            TextColor(Color::srgb(0.7, 0.7, 0.7)),
        ));
        
        // === Snap to axis views ===
        // Top row (Y+)
        parent.spawn((
            Button,
            Node {
                width: Val::Px(35.0),
                height: Val::Px(22.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                margin: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.2, 0.6, 0.2)),
            GizmoAxis { axis: Vec3::Y },
        )).with_children(|btn| {
            btn.spawn((
                Text::new("Top"),
                TextFont { font_size: 10.0, ..default() },
                TextColor(Color::WHITE),
            ));
        });
        
        // Middle row (X-, Front, X+)
        parent.spawn(Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            ..default()
        }).with_children(|row| {
            // Left view
            row.spawn((
                Button,
                Node {
                    width: Val::Px(35.0),
                    height: Val::Px(22.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.6, 0.2, 0.2)),
                GizmoAxis { axis: Vec3::NEG_X },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("Left"),
                    TextFont { font_size: 10.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
            
            // Front view
            row.spawn((
                Button,
                Node {
                    width: Val::Px(35.0),
                    height: Val::Px(22.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.2, 0.2, 0.6)),
                GizmoAxis { axis: Vec3::Z },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("Front"),
                    TextFont { font_size: 10.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
            
            // Right view
            row.spawn((
                Button,
                Node {
                    width: Val::Px(35.0),
                    height: Val::Px(22.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.6, 0.2, 0.2)),
                GizmoAxis { axis: Vec3::X },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("Right"),
                    TextFont { font_size: 10.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
        });
        
        // Bottom and Back row
        parent.spawn(Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            ..default()
        }).with_children(|row| {
            // Bottom view
            row.spawn((
                Button,
                Node {
                    width: Val::Px(35.0),
                    height: Val::Px(22.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.2, 0.6, 0.2)),
                GizmoAxis { axis: Vec3::NEG_Y },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("Bot"),
                    TextFont { font_size: 10.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
            
            // Back view
            row.spawn((
                Button,
                Node {
                    width: Val::Px(35.0),
                    height: Val::Px(22.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.2, 0.2, 0.6)),
                GizmoAxis { axis: Vec3::NEG_Z },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("Back"),
                    TextFont { font_size: 10.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
        });
        
        // Separator
        parent.spawn((
            Node {
                width: Val::Px(120.0),
                height: Val::Px(1.0),
                margin: UiRect::vertical(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.4, 0.4, 0.4)),
        ));
        
        // Flip 180° button - for upside-down models
        parent.spawn((
            Button,
            Node {
                width: Val::Px(120.0),
                height: Val::Px(26.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                margin: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.6, 0.3, 0.1)),
            RotateButton { axis: Vec3::X, direction: 2.0 }, // 2.0 = 180 degrees
        )).with_children(|btn| {
            btn.spawn((
                Text::new("Flip Model 180°"),
                TextFont { font_size: 11.0, ..default() },
                TextColor(Color::WHITE),
            ));
        });
        
        // Separator
        parent.spawn((
            Node {
                width: Val::Px(120.0),
                height: Val::Px(1.0),
                margin: UiRect::vertical(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.4, 0.4, 0.4)),
        ));
        
        // === 90° Rotation controls ===
        parent.spawn((
            Text::new("Rotate Model 90°"),
            TextFont { font_size: 10.0, ..default() },
            TextColor(Color::srgb(0.7, 0.7, 0.7)),
        ));
        
        // Pitch controls (rotate around X axis - tilt up/down)
        parent.spawn(Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        }).with_children(|row| {
            row.spawn((
                Text::new("Pitch"),
                TextFont { font_size: 9.0, ..default() },
                TextColor(Color::srgb(0.5, 0.5, 0.5)),
                Node { width: Val::Px(30.0), ..default() },
            ));
            
            row.spawn((
                Button,
                Node {
                    width: Val::Px(25.0),
                    height: Val::Px(20.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.5, 0.3, 0.1)),
                RotateButton { axis: Vec3::X, direction: 1.0 },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("↑"),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
            
            row.spawn((
                Button,
                Node {
                    width: Val::Px(25.0),
                    height: Val::Px(20.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.5, 0.3, 0.1)),
                RotateButton { axis: Vec3::X, direction: -1.0 },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("↓"),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
        });
        
        // Yaw controls (rotate around Y axis - turn left/right)
        parent.spawn(Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        }).with_children(|row| {
            row.spawn((
                Text::new("Yaw"),
                TextFont { font_size: 9.0, ..default() },
                TextColor(Color::srgb(0.5, 0.5, 0.5)),
                Node { width: Val::Px(30.0), ..default() },
            ));
            
            row.spawn((
                Button,
                Node {
                    width: Val::Px(25.0),
                    height: Val::Px(20.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.1, 0.4, 0.5)),
                RotateButton { axis: Vec3::Y, direction: 1.0 },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("←"),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
            
            row.spawn((
                Button,
                Node {
                    width: Val::Px(25.0),
                    height: Val::Px(20.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.1, 0.4, 0.5)),
                RotateButton { axis: Vec3::Y, direction: -1.0 },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("→"),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
        });
        
        // Roll controls (rotate around Z axis - tilt sideways) - for upside down
        parent.spawn(Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        }).with_children(|row| {
            row.spawn((
                Text::new("Roll"),
                TextFont { font_size: 9.0, ..default() },
                TextColor(Color::srgb(0.5, 0.5, 0.5)),
                Node { width: Val::Px(30.0), ..default() },
            ));
            
            row.spawn((
                Button,
                Node {
                    width: Val::Px(25.0),
                    height: Val::Px(20.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.4, 0.1, 0.5)),
                RotateButton { axis: Vec3::Z, direction: 1.0 },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("↶"),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
            
            row.spawn((
                Button,
                Node {
                    width: Val::Px(25.0),
                    height: Val::Px(20.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.4, 0.1, 0.5)),
                RotateButton { axis: Vec3::Z, direction: -1.0 },
            )).with_children(|btn| {
                btn.spawn((
                    Text::new("↷"),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
        });
    });
}

fn update_gizmo_camera() {
    // No longer needed with UI-based gizmo
}

fn handle_gizmo_click(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor, &GizmoAxis),
        (Changed<Interaction>, With<Button>, Without<RotateButton>)
    >,
    mut camera_query: Query<&mut OrbitCamera, With<Camera3d>>,
) {
    for (interaction, mut color, gizmo_axis) in &mut interaction_query {
        let base_color = if gizmo_axis.axis.x.abs() > 0.5 {
            Color::srgb(0.6, 0.2, 0.2) // Red for X
        } else if gizmo_axis.axis.y.abs() > 0.5 {
            Color::srgb(0.2, 0.6, 0.2) // Green for Y
        } else {
            Color::srgb(0.2, 0.2, 0.6) // Blue for Z
        };
        
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::WHITE);
                
                let Ok(mut orbit) = camera_query.single_mut() else { return };
                
                // Set camera orientation based on which axis was clicked
                if gizmo_axis.axis == Vec3::X {
                    // Look along +X (Right view)
                    orbit.yaw = -std::f32::consts::FRAC_PI_2;
                    orbit.pitch = 0.0;
                } else if gizmo_axis.axis == Vec3::NEG_X {
                    // Look along -X (Left view)
                    orbit.yaw = std::f32::consts::FRAC_PI_2;
                    orbit.pitch = 0.0;
                } else if gizmo_axis.axis == Vec3::Y {
                    // Look from above (Top view)
                    orbit.pitch = std::f32::consts::FRAC_PI_2 - 0.01;
                    orbit.yaw = 0.0;
                } else if gizmo_axis.axis == Vec3::NEG_Y {
                    // Look from below (Bottom view)
                    orbit.pitch = -std::f32::consts::FRAC_PI_2 + 0.01;
                    orbit.yaw = 0.0;
                } else if gizmo_axis.axis == Vec3::Z {
                    // Front view
                    orbit.yaw = 0.0;
                    orbit.pitch = 0.0;
                } else if gizmo_axis.axis == Vec3::NEG_Z {
                    // Back view
                    orbit.yaw = std::f32::consts::PI;
                    orbit.pitch = 0.0;
                }
            }
            Interaction::Hovered => {
                *color = BackgroundColor(base_color.lighter(0.2));
            }
            Interaction::None => {
                *color = BackgroundColor(base_color);
            }
        }
    }
}

fn handle_rotate_button(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor, &RotateButton),
        (Changed<Interaction>, With<Button>)
    >,
    mut model_rotation: ResMut<ModelRotation>,
) {
    for (interaction, mut color, rotate_btn) in &mut interaction_query {
        let base_color = if rotate_btn.axis == Vec3::X && rotate_btn.direction.abs() > 1.5 {
            Color::srgb(0.6, 0.3, 0.1) // Orange-brown for flip 180
        } else if rotate_btn.axis == Vec3::X {
            Color::srgb(0.5, 0.3, 0.1) // Orange for pitch
        } else if rotate_btn.axis == Vec3::Y {
            Color::srgb(0.1, 0.4, 0.5) // Cyan for yaw
        } else {
            Color::srgb(0.4, 0.1, 0.5) // Purple for roll
        };
        
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::WHITE);
                
                let step = std::f32::consts::FRAC_PI_2 * rotate_btn.direction; // 90 degrees (or 180 if direction=2)
                
                if rotate_btn.axis == Vec3::X {
                    // Pitch - rotate model around X axis
                    model_rotation.pitch += step;
                } else if rotate_btn.axis == Vec3::Y {
                    // Yaw - rotate model around Y axis
                    model_rotation.yaw += step;
                } else if rotate_btn.axis == Vec3::Z {
                    // Roll - rotate model around Z axis
                    model_rotation.roll += step;
                }
            }
            Interaction::Hovered => {
                *color = BackgroundColor(base_color.lighter(0.2));
            }
            Interaction::None => {
                *color = BackgroundColor(base_color);
            }
        }
    }
}

fn apply_model_rotation(
    model_rotation: Res<ModelRotation>,
    mut splat_query: Query<&mut Transform, With<GaussianSplat>>,
    mut cube_query: Query<&mut Transform, (With<ReferenceCube>, Without<GaussianSplat>, Without<CoordinateAxis>)>,
    mut axes_query: Query<(&mut Transform, &CoordinateAxis), (Without<GaussianSplat>, Without<ReferenceCube>)>,
) {
    // Only update if rotation changed
    if !model_rotation.is_changed() {
        return;
    }
    
    // Create rotation quaternion from euler angles
    let rotation = Quat::from_euler(
        EulerRot::XYZ,
        model_rotation.pitch,
        model_rotation.yaw,
        model_rotation.roll,
    );
    
    // Apply rotation to gaussian splat
    for mut transform in &mut splat_query {
        transform.rotation = rotation;
    }
    
    // Apply rotation to reference cube
    if let Ok(mut transform) = cube_query.single_mut() {
        transform.rotation = rotation;
    }
    
    // Apply rotation to coordinate axes (they need special handling to stay at origin)
    for (mut transform, axis_marker) in &mut axes_query {
        // Get original axis position before rotation
        let original_pos = if axis_marker.0.x.abs() > 0.5 {
            Vec3::new(1.0, 0.0, 0.0) // X axis
        } else if axis_marker.0.y.abs() > 0.5 {
            Vec3::new(0.0, 1.0, 0.0) // Y axis
        } else {
            Vec3::new(0.0, 0.0, 1.0) // Z axis
        };
        
        transform.rotation = rotation;
        transform.translation = rotation * original_pos;
    }
}

fn handle_toggle_mouse_look(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<ToggleMouseLookButton>)
    >,
    mut text_query: Query<&mut Text, With<MouseLookStatusText>>,
    mut mouse_look: ResMut<MouseLookEnabled>,
) {
    for (interaction, mut color) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.5, 0.2, 0.5));
                // Toggle mouse look
                mouse_look.0 = !mouse_look.0;
                
                // Update button text
                if let Ok(mut text) = text_query.single_mut() {
                    text.0 = if mouse_look.0 {
                        "Mouse Look: ON".to_string()
                    } else {
                        "Mouse Look: OFF".to_string()
                    };
                }
            }
            Interaction::Hovered => {
                *color = BackgroundColor(Color::srgb(0.5, 0.2, 0.5));
            }
            Interaction::None => {
                *color = BackgroundColor(Color::srgb(0.4, 0.15, 0.4));
            }
        }
    }
}
