pub fn mode(painter:&eframe::egui::Painter,rect:eframe::egui::Rect,mode:crate::performance::Mode){
    use eframe::egui::{self,Color32,Stroke};
    let point=|x:f32,y:f32|egui::pos2(rect.left()+x*rect.width(),rect.top()+y*rect.height());
    let color=match mode{crate::performance::Mode::Efficiency=>Color32::from_rgb(83,225,157),crate::performance::Mode::Balanced=>Color32::from_rgb(107,184,255),crate::performance::Mode::Performance=>Color32::from_rgb(255,184,80)};
    let stroke=Stroke::new(2.5_f32,color);
    match mode {
        crate::performance::Mode::Efficiency=>{
            painter.add(egui::epaint::CubicBezierShape::from_points_stroke([point(0.22,0.74),point(0.02,0.32),point(0.54,0.12),point(0.85,0.14)],false,Color32::TRANSPARENT,stroke));
            painter.add(egui::epaint::CubicBezierShape::from_points_stroke([point(0.85,0.14),point(0.88,0.57),point(0.59,0.94),point(0.22,0.74)],false,Color32::TRANSPARENT,stroke));
            painter.line_segment([point(0.13,0.88),point(0.65,0.36)],stroke);
            painter.line_segment([point(0.38,0.63),point(0.37,0.43)],stroke);
        },
        crate::performance::Mode::Balanced=>{
            for (a,b) in [((0.5,0.18),(0.5,0.83)),((0.2,0.34),(0.8,0.34)),((0.33,0.85),(0.67,0.85))]{painter.line_segment([point(a.0,a.1),point(b.0,b.1)],stroke);}
            for x in [0.24_f32,0.76_f32]{painter.line_segment([point(x,0.34),point(x-0.13,0.61)],stroke);painter.line_segment([point(x,0.34),point(x+0.13,0.61)],stroke);painter.add(egui::Shape::convex_polygon(vec![point(x-0.14,0.61),point(x+0.14,0.61),point(x+0.08,0.7),point(x-0.08,0.7)],color,Stroke::NONE));}
        },
        crate::performance::Mode::Performance=>{
            painter.add(egui::Shape::convex_polygon(vec![point(0.57,0.08),point(0.2,0.55),point(0.46,0.55)],color,Stroke::NONE));
            painter.add(egui::Shape::convex_polygon(vec![point(0.46,0.45),point(0.8,0.45),point(0.39,0.94)],color,Stroke::NONE));
        }
    }
}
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
