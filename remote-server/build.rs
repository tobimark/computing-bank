fn main() {
    tonic_build::compile_protos("proto/llama.proto").unwrap();
}