use std::env;

fn main() {
    slint_build::compile("ui/app.slint").unwrap();
    println!("cargo:rerun-if-changed=shim/shim.cpp");
    println!("cargo:rerun-if-env-changed=DISCORD_SDK_INCLUDE");
    println!("cargo:rerun-if-env-changed=DISCORD_SDK_LIB");

    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "android" {
        return;
    }

    let include = env::var("DISCORD_SDK_INCLUDE").expect("DISCORD_SDK_INCLUDE is not set");
    let lib = env::var("DISCORD_SDK_LIB").expect("DISCORD_SDK_LIB is not set");

    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .file("shim/shim.cpp")
        .include(include)
        .cpp_link_stdlib(None::<&str>)
        .compile("p4shim");

    println!("cargo:rustc-link-search=native={lib}");
    println!("cargo:rustc-link-lib=dylib=discord_partner_sdk");
    println!("cargo:rustc-link-lib=static:-bundle=c++_static");
    println!("cargo:rustc-link-lib=static:-bundle=c++abi");
}
