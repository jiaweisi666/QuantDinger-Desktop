use quantdinger_desktop_lib::service::{AppState, ServiceManager};
use std::path::PathBuf;

fn test_state() -> AppState {
    let logs = PathBuf::from(r"D:\Project\QuantDingerDesktop\.cache\integration-logs");
    AppState::new(ServiceManager::new(logs).expect("service manager"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "operates on the real local Docker deployment; run explicitly"]
async fn stop_preserves_another_project_then_start_recovers() {
    let state = test_state();
    let stopped = state.stop_services().await.expect("compose stop");
    assert!(
        !stopped.ready,
        "QuantDinger must not report ready after stop"
    );
    assert!(
        stopped.docker_running,
        "Docker Desktop must remain running while another test container exists"
    );
    assert!(
        stopped.message.contains("其他项目"),
        "stop message must explain why Docker was retained: {}",
        stopped.message
    );

    let started = state.start_services().await.expect("compose start");
    assert!(started.ready, "QuantDinger did not recover after stop");
    assert_eq!(started.healthy_services, started.expected_services);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "operates on the real local Docker deployment; run explicitly"]
async fn stop_without_other_containers_stops_docker_gracefully() {
    let state = test_state();
    let stopped = state
        .stop_services()
        .await
        .expect("compose and Docker stop");
    assert!(
        !stopped.ready,
        "QuantDinger must not report ready after stop"
    );
    assert!(
        !stopped.engine_running,
        "Docker Engine must be stopped when no other container is running"
    );
    assert!(
        stopped.message.contains("Docker Desktop 已正常停止"),
        "unexpected stop message: {}",
        stopped.message
    );
}
