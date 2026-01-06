//! Build script to compile protocol buffer definitions.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Compile the proto file from the protocol repo
    tonic_build::configure()
        .build_server(true)
        .build_client(false) // Daemon is server only
        .compile(
            &["../npc-society-protocol/proto/npc_society/v1/npc_society.proto"],
            &["../npc-society-protocol/proto"],
        )?;

    // Rerun if proto files change
    println!("cargo:rerun-if-changed=../npc-society-protocol/proto/npc_society/v1/npc_society.proto");

    Ok(())
}

