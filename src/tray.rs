use std::{ffi::c_void, sync::{Once, OnceLock, atomic::{AtomicU32, Ordering}}};
type Handle=*mut c_void;
static INIT:Once=Once::new();
static COMMAND:AtomicU32=AtomicU32::new(0);
static CONTEXT:OnceLock<eframe::egui::Context>=OnceLock::new();
static CHILDREN:std::sync::Mutex<Vec<u32>>=std::sync::Mutex::new(Vec::new());
static MAIN_POSITION:std::sync::Mutex<Option<(i32,i32)>>=std::sync::Mutex::new(None);
#[repr(C)] struct Rect {left:i32,top:i32,right:i32,bottom:i32}
pub fn park_main_window() {unsafe {
    let title=wide("PulsePanel");
    let window=FindWindowW(std::ptr::null(),title.as_ptr());
    if window.is_null(){return;}
    let mut rect=Rect{left:0,top:0,right:0,bottom:0};
    if GetWindowRect(window,&mut rect)!=0 {
        if let Ok(mut saved)=MAIN_POSITION.lock(){if saved.is_none(){*saved=Some((rect.left,rect.top));}}
        // Keep the shared OpenGL context painting while Settings is out of view.
        SetWindowPos(window,std::ptr::null_mut(),-32000,-32000,0,0,0x0015);
    }
}}
pub fn children(ids:Vec<u32>) {if let Ok(mut children)=CHILDREN.lock(){*children=ids;}}
fn dispatch(command:u32) {
    if command==3 {
        shutdown();
        #[link(name="kernel32")] unsafe extern "system" {
            fn OpenProcess(access:u32,inherit:i32,id:u32)->Handle;
            fn TerminateProcess(process:Handle,code:u32)->i32;
            fn CloseHandle(handle:Handle)->i32;
        }
        if let Ok(children)=CHILDREN.lock() {for &id in children.iter() {unsafe {
            let handle=OpenProcess(1,0,id);
            if !handle.is_null(){TerminateProcess(handle,0);CloseHandle(handle);}
        }}}
        std::process::exit(0);
    }
    COMMAND.store(command,Ordering::Release);
    if let Some(ctx)=CONTEXT.get() {
        ctx.send_viewport_cmd_to(eframe::egui::ViewportId::ROOT,eframe::egui::ViewportCommand::Visible(true));
        unsafe {
            let title=wide("PulsePanel");
            let window=FindWindowW(std::ptr::null(),title.as_ptr());
            if !window.is_null() {
                if let Ok(mut saved)=MAIN_POSITION.lock(){if let Some((x,y))=saved.take(){SetWindowPos(window,std::ptr::null_mut(),x,y,0,0,0x0015);}}
                ShowWindow(window,9);SetForegroundWindow(window);
            }
        }
        ctx.request_repaint_of(eframe::egui::ViewportId::ROOT);
    }
}
#[repr(C)] struct Point {x:i32,y:i32}
#[repr(C)] struct WindowClass {style:u32,proc:Option<unsafe extern "system" fn(Handle,u32,usize,isize)->isize>,class_extra:i32,window_extra:i32,instance:Handle,icon:Handle,cursor:Handle,background:Handle,menu:*const u16,name:*const u16}
#[repr(C)] struct IconData {size:u32,window:Handle,id:u32,flags:u32,message:u32,icon:Handle,tip:[u16;128],state:u32,state_mask:u32,info:[u16;256],version:u32,title:[u16;64],info_flags:u32,guid:[u8;16],balloon:Handle}
#[link(name="user32")] unsafe extern "system" {
    fn RegisterClassW(class:*const WindowClass)->u16;
    fn FindWindowW(class:*const u16,title:*const u16)->Handle;
    fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:Handle,menu:Handle,instance:Handle,param:Handle)->Handle;
    fn DefWindowProcW(window:Handle,message:u32,w:usize,l:isize)->isize;
    fn LoadIconW(instance:Handle,name:*const u16)->Handle;
    fn CreateIcon(instance:Handle,width:i32,height:i32,planes:u8,bits:u8,and:*const u8,xor:*const u8)->Handle;
    fn RegisterHotKey(window:Handle,id:i32,modifiers:u32,key:u32)->i32;
    fn CreatePopupMenu()->Handle;
    fn AppendMenuW(menu:Handle,flags:u32,id:usize,text:*const u16)->i32;
    fn TrackPopupMenu(menu:Handle,flags:u32,x:i32,y:i32,reserved:i32,window:Handle,rect:*const c_void)->u32;
    fn DestroyMenu(menu:Handle)->i32;
    fn SetForegroundWindow(window:Handle)->i32;
    fn GetCursorPos(point:*mut Point)->i32;
    fn PostMessageW(window:Handle,message:u32,w:usize,l:isize)->i32;
    fn ShowWindow(window:Handle,command:i32)->i32;
    fn GetWindowRect(window:Handle,rect:*mut Rect)->i32;
    fn SetWindowPos(window:Handle,after:Handle,x:i32,y:i32,width:i32,height:i32,flags:u32)->i32;
}
#[link(name="kernel32")] unsafe extern "system" {fn GetModuleHandleW(name:*const u16)->Handle;}
#[link(name="shell32")] unsafe extern "system" {fn Shell_NotifyIconW(message:u32,data:*const IconData)->i32;}
fn wide(text:&str)->Vec<u16> {text.encode_utf16().chain(Some(0)).collect()}
unsafe extern "system" fn window_proc(window:Handle,message:u32,w:usize,l:isize)->isize {
    unsafe {
        if message==0x0312 {dispatch(2);return 0;}
        if message==0x0111 {dispatch((w & 0xffff) as u32);return 0;}
        if message==0x8001 {
            if l as u32==0x0203 {dispatch(1);}
            if l as u32==0x0205 || l as u32==0x007b {
                let menu=CreatePopupMenu();
                for (id,label) in [(1,"Show PulsePanel"),(2,"Toggle overlay (Ctrl+Alt+O)"),(3,"Exit")] {
                    let text=wide(label);AppendMenuW(menu,0,id,text.as_ptr());
                }
                let mut point=Point{x:0,y:0};GetCursorPos(&mut point);SetForegroundWindow(window);
                let selected=TrackPopupMenu(menu,0x0102,point.x,point.y,0,window,std::ptr::null());
                PostMessageW(window,0,0,0);
                DestroyMenu(menu);
                if selected!=0 {dispatch(selected);}
            }
            return 0;
        }
        DefWindowProcW(window,message,w,l)
    }
}
pub fn initialize(ctx:&eframe::egui::Context) {
    let _=CONTEXT.set(ctx.clone());
    INIT.call_once(||unsafe {
        let instance=GetModuleHandleW(std::ptr::null());let name=wide("RustyMonitorTray");
        let image=crate::icon::data();
        let mut bgra=image.rgba.clone();for pixel in bgra.chunks_exact_mut(4){pixel.swap(0,2);}
        let mask=vec![0u8;512];
        let custom=CreateIcon(instance,64,64,1,32,mask.as_ptr(),bgra.as_ptr());
        let icon=if custom.is_null(){LoadIconW(std::ptr::null_mut(),32512usize as *const u16)}else{custom};
        let class=WindowClass{style:0,proc:Some(window_proc),class_extra:0,window_extra:0,instance,icon,cursor:std::ptr::null_mut(),background:std::ptr::null_mut(),menu:std::ptr::null(),name:name.as_ptr()};
        RegisterClassW(&class);
        let window=CreateWindowExW(0,name.as_ptr(),name.as_ptr(),0,0,0,0,0,std::ptr::null_mut(),std::ptr::null_mut(),instance,std::ptr::null_mut());
        if window.is_null() {return;}
        let mut data:IconData=std::mem::zeroed();
        data.size=std::mem::size_of::<IconData>() as u32;data.window=window;data.id=1;data.flags=7;data.message=0x8001;data.icon=icon;
        let tip=wide("PulsePanel - Ctrl+Alt+O toggles overlay");data.tip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(0,&data);
        RegisterHotKey(window,1,0x4003,0x4F);
    });
}
pub fn command()->u32 {COMMAND.swap(0,Ordering::AcqRel)}
pub fn shutdown() {unsafe {
    let name=wide("RustyMonitorTray");
    let mut data:IconData=std::mem::zeroed();
    data.size=std::mem::size_of::<IconData>() as u32;
    data.window=FindWindowW(name.as_ptr(),name.as_ptr());data.id=1;
    Shell_NotifyIconW(2,&data);
}}
