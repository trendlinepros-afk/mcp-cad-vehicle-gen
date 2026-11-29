//! Links OpenCascade dynamically (LGPL: the DLLs ship beside the worker).
//!
//! Finds OCCT through OCCT_INCLUDE_DIR / OCCT_LIB_DIR, falling back to the
//! Debian/Ubuntu package layout (`apt install libocct-modeling-algorithms-dev`).

use std::env;
use std::path::PathBuf;

const LIBS: &[&str] = &[
    "TKernel",
    "TKMath",
    "TKG2d",
    "TKG3d",
    "TKGeomBase",
    "TKBRep",
    "TKGeomAlgo",
    "TKTopAlgo",
    "TKPrim",
    "TKBO",
    "TKBool",
    "TKFillet",
    "TKShHealing",
    "TKMesh",
];

fn main() {
    println!("cargo:rerun-if-env-changed=OCCT_INCLUDE_DIR");
    println!("cargo:rerun-if-env-changed=OCCT_LIB_DIR");
    println!("cargo:rerun-if-changed=cpp/bridge.cpp");
    println!("cargo:rerun-if-changed=cpp/bridge.h");

    let include = env::var_os("OCCT_INCLUDE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/include/opencascade"));
    if !include.join("Standard_Version.hxx").exists() {
        panic!(
            "OpenCascade headers not found in {}. Install OCCT (Ubuntu: apt install \
             libocct-modeling-algorithms-dev) or set OCCT_INCLUDE_DIR and OCCT_LIB_DIR.",
            include.display()
        );
    }
    if let Some(lib) = env::var_os("OCCT_LIB_DIR") {
        println!(
            "cargo:rustc-link-search=native={}",
            PathBuf::from(lib).display()
        );
    }
    for lib in LIBS {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }

    let mut build = cxx_build::bridge("src/lib.rs");
    build.file("cpp/bridge.cpp").include(&include).std("c++17");
    // Ubuntu's OCCT 7.6 package is missing one header; supply it if absent.
    if !include.join("NCollection_AliasedArray.hxx").exists() {
        build.include("compat");
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        build.flag("/EHsc").flag("/bigobj");
    } else {
        build.flag_if_supported("-Wno-deprecated-declarations");
    }
    build.compile("vs_occt_bridge");
}
