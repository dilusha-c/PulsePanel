pub fn data()->eframe::egui::IconData {
    let size=64usize;
    let mut rgba=vec![0u8;size*size*4];
    let points=[(10.0f32,34.0f32),(23.0,34.0),(28.0,19.0),(36.0,46.0),(42.0,29.0),(46.0,34.0),(54.0,34.0)];
    for y in 0..size {for x in 0..size {
        let px=x as f32+0.5;let py=y as f32+0.5;
        let cx=px.clamp(13.0,51.0);let cy=py.clamp(13.0,51.0);
        if (px-cx).hypot(py-cy)>11.0 {continue;}
        let pulse=points.windows(2).any(|p| {
            let (a,b)=(p[0],p[1]);let dx=b.0-a.0;let dy=b.1-a.1;
            let t=(((px-a.0)*dx+(py-a.1)*dy)/(dx*dx+dy*dy)).clamp(0.0,1.0);
            (px-a.0-t*dx).hypot(py-a.1-t*dy)<2.4
        });
        let color=if pulse {[100,225,177,255]} else {[22,29,38,255]};
        rgba[(y*size+x)*4..(y*size+x)*4+4].copy_from_slice(&color);
    }}
    eframe::egui::IconData{rgba,width:64,height:64}
}
