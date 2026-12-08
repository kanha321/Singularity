use clap::Subcommand;
use singularity_client::{RemoteInputStatus, SingularityClient};

#[derive(Subcommand)]
pub enum InputAction {
    /// Start forwarding desktop keyboard and mouse to connected Android phone
    On,
    /// Stop forwarding and restore desktop input
    Off,
    /// Toggle desktop-to-phone remote input forwarding
    Toggle,
    /// Query current remote input forwarding state
    Status,
}

fn print_status(st: &RemoteInputStatus) {
    let icon = if st.active { "🟢" } else { "⚪" };
    let link = if st.connected { "connected" } else { "offline" };
    println!("{icon} Remote Input: {} (scrcpy control: {link}, UHID ready: {})",
        if st.active { "ACTIVE" } else { "INACTIVE" },
        st.hid_ready
    );
}

pub async fn handle_input_cmd(client: &SingularityClient, action: InputAction) -> Result<(), Box<dyn std::error::Error>> {
    let st = match action {
        InputAction::On => client.set_remote_input(true).await?,
        InputAction::Off => client.set_remote_input(false).await?,
        InputAction::Toggle => client.toggle_remote_input().await?,
        InputAction::Status => client.get_remote_input_status().await?,
    };
    print_status(&st);
    Ok(())
}
