use std::io::Result;

fn main() -> Result<()> {
    tonic_prost_build::configure()
        .build_server(false)
        .build_client(true)
        .emit_rerun_if_changed(true)
        .compile_protos(
            &[
                "xai-proto/proto/xai/api/v1/chat.proto",
                "xai-proto/proto/xai/api/v1/models.proto",
                "xai-proto/proto/xai/api/v1/usage.proto",
            ],
            &["xai-proto/proto"],
        )?;
    Ok(())
}
