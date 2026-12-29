fn main() {
    #[cfg(feature = "cubiomes-native")]
    {
        println!("cargo:rerun-if-changed=c/cubiomes/");
        
        let mut build = cc::Build::new();
        build.include("c/cubiomes");
        build.file("c/cubiomes/biomenoise.c");
        build.file("c/cubiomes/biomes.c");
        build.file("c/cubiomes/finders.c");
        build.file("c/cubiomes/generator.c");
        build.file("c/cubiomes/layers.c");
        build.file("c/cubiomes/noise.c");
        build.file("c/cubiomes/quadbase.c");
        build.file("c/cubiomes/util.c");
        build.file("c/cubiomes/cubiomes_bridge.c");
        
        // Optimize for speed
        build.opt_level(3);
        
        // Add architecture-specific flags
        let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
        let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        
        if target_arch == "x86_64" {
            if target_env == "msvc" {
                build.flag("/arch:AVX2");
                build.flag("/wd4244"); // conversion loss of data
                build.flag("/wd4267"); // conversion from size_t to int
                build.flag("/wd4996"); // deprecated functions
            } else {
                build.flag("-mavx2");
            }
        }
        
        build.compile("cubiomes");
    }
}

