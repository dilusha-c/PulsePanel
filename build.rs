use std::{env,fs,path::PathBuf,process::Command};
fn main(){
    if env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("windows"){return;}
    let out=PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut bitmap=Vec::new();
    for v in [40u32,64,128,0x00200001,0,16384,0,0,0,0]{bitmap.extend(v.to_le_bytes());}
    let points=[(10f32,34f32),(23.,34.),(28.,19.),(36.,46.),(42.,29.),(46.,34.),(54.,34.)];
    for y in (0..64).rev(){for x in 0..64{let px=x as f32+0.5;let py=y as f32+0.5;
        let inside=(px-px.clamp(13.,51.)).hypot(py-py.clamp(13.,51.))<=11.;
        let pulse=points.windows(2).any(|p|{let(a,b)=(p[0],p[1]);let dx=b.0-a.0;let dy=b.1-a.1;let t=(((px-a.0)*dx+(py-a.1)*dy)/(dx*dx+dy*dy)).clamp(0.,1.);(px-a.0-t*dx).hypot(py-a.1-t*dy)<2.4});
        bitmap.extend(if !inside{[0,0,0,0]}else if pulse{[177,225,100,255]}else{[38,29,22,255]});
    }}
    bitmap.extend([0u8;512]);
    let mut ico=vec![0,0,1,0,1,0,64,64,0,0,1,0,32,0];ico.extend((bitmap.len() as u32).to_le_bytes());ico.extend(22u32.to_le_bytes());ico.extend(bitmap);
    fs::write(out.join("pulse.ico"),ico).unwrap();
    fs::write(out.join("pulse.rc"),"1 ICON \"pulse.ico\"\n").unwrap();
    let sdk=PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let mut versions:Vec<_>=fs::read_dir(sdk).unwrap().flatten().map(|e|e.path()).filter(|p|p.join("x64/rc.exe").exists()).collect();versions.sort();
    let rc=versions.last().expect("Windows SDK resource compiler required").join("x64/rc.exe");
    assert!(Command::new(rc).current_dir(&out).args(["/nologo","/fo","pulse.res","pulse.rc"]).status().unwrap().success());
    println!("cargo:rustc-link-arg={}",out.join("pulse.res").display());
    println!("cargo:rerun-if-changed=build.rs");
}
