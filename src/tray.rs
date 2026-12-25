use std::{ffi::c_void, sync::{Once, OnceLock, atomic::{AtomicU32, Ordering}}};
type Handle=*mut c_void;
static INIT:Once=Once::new();
static COMMAND:AtomicU32=AtomicU32::new(0);
static OPEN_CHORD_TICKS:AtomicU32=AtomicU32::new(0);
static CONTEXT:OnceLock<eframe::egui::Context>=OnceLock::new();
static CHILDREN:std::sync::Mutex<Vec<u32>>=std::sync::Mutex::new(Vec::new());
static MAIN_POSITION:std::sync::Mutex<Option<(i32,i32)>>=std::sync::Mutex::new(None);
pub fn hide_main_window() {unsafe {
    let title=wide("PulsePanel");
    let window=FindWindowW(std::ptr::null(),title.as_ptr());
    if !window.is_null(){ShowWindow(window,0);}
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
        if command==1 {ctx.send_viewport_cmd_to(eframe::egui::ViewportId::ROOT,eframe::egui::ViewportCommand::Visible(true));}
        if command==1 {unsafe {
            let title=wide("PulsePanel");
            let window=FindWindowW(std::ptr::null(),title.as_ptr());
            if !window.is_null() {
                if let Ok(mut saved)=MAIN_POSITION.lock(){if let Some((x,y))=saved.take(){SetWindowPos(window,std::ptr::null_mut(),x,y,0,0,0x0015);}}
                ShowWindow(window,9);SetForegroundWindow(window);
            }
        }}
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
    fn GetAsyncKeyState(key:i32)->i16;
    fn SetTimer(window:Handle,id:usize,interval:u32,callback:Option<unsafe extern "system" fn(Handle,u32,usize,u32)>)->usize;
    fn KillTimer(window:Handle,id:usize)->i32;
    fn SetWindowsHookExW(kind:i32,callback:Option<unsafe extern "system" fn(i32,usize,isize)->isize>,module:Handle,thread:u32)->Handle;
    fn CallNextHookEx(hook:Handle,code:i32,w:usize,l:isize)->isize;
    fn CreatePopupMenu()->Handle;
    fn AppendMenuW(menu:Handle,flags:u32,id:usize,text:*const u16)->i32;
    fn TrackPopupMenu(menu:Handle,flags:u32,x:i32,y:i32,reserved:i32,window:Handle,rect:*const c_void)->u32;
    fn DestroyMenu(menu:Handle)->i32;
    fn SetForegroundWindow(window:Handle)->i32;
    fn GetCursorPos(point:*mut Point)->i32;
    fn PostMessageW(window:Handle,message:u32,w:usize,l:isize)->i32;
    fn ShowWindow(window:Handle,command:i32)->i32;
    fn SetWindowPos(window:Handle,after:Handle,x:i32,y:i32,width:i32,height:i32,flags:u32)->i32;
}
#[link(name="kernel32")] unsafe extern "system" {fn GetModuleHandleW(name:*const u16)->Handle;}
#[link(name="shell32")] unsafe extern "system" {fn Shell_NotifyIconW(message:u32,data:*const IconData)->i32;}
fn wide(text:&str)->Vec<u16> {text.encode_utf16().chain(Some(0)).collect()}
unsafe extern "system" fn open_chord_hook(code:i32,w:usize,l:isize)->isize {unsafe {
    // Consume W only during the short Ctrl+Q chord, avoiding Ctrl+W actions
    // such as closing a browser tab in the foreground application.
    if code>=0 && (w==0x0100 || w==0x0104) && l!=0 && *(l as *const u32)==0x57 && GetAsyncKeyState(0x11)<0 && OPEN_CHORD_TICKS.swap(0,Ordering::Relaxed)>0 {
        dispatch(1);return 1;
    }
    CallNextHookEx(std::ptr::null_mut(),code,w,l)
}}
unsafe extern "system" fn window_proc(window:Handle,message:u32,w:usize,l:isize)->isize {
    unsafe {
        if message==0x0312 {
            if w==8 {
                if GetAsyncKeyState(0x57)<0 {dispatch(1);}
                else {OPEN_CHORD_TICKS.store(12,Ordering::Relaxed);if SetTimer(window,81,25,None)==0 {OPEN_CHORD_TICKS.store(0,Ordering::Relaxed);dispatch(8);}}
            }else{dispatch(if w==1 {2}else{w as u32});}
            return 0;
        }
        if message==0x0113 && w==81 {
            let ticks=OPEN_CHORD_TICKS.load(Ordering::Relaxed);
            if GetAsyncKeyState(0x57)<0 && GetAsyncKeyState(0x11)<0 {
                KillTimer(window,81);OPEN_CHORD_TICKS.store(0,Ordering::Relaxed);dispatch(1);
            }else if ticks<=1 {
                KillTimer(window,81);OPEN_CHORD_TICKS.store(0,Ordering::Relaxed);
                if ticks>0 {dispatch(8);}
            }else{OPEN_CHORD_TICKS.store(ticks-1,Ordering::Relaxed);}
            return 0;
        }
        if message==0x0111 {dispatch((w & 0xffff) as u32);return 0;}
        if message==0x8001 {
            if l as u32==0x0203 {dispatch(1);}
            if l as u32==0x0205 || l as u32==0x007b {
                let menu=CreatePopupMenu();
                for (id,label) in [(1,"Show PulsePanel (Ctrl+Q+W)"),(2,"Toggle overlay (Ctrl+Alt+O)"),(8,"Next mode (Ctrl+Q)"),(4,"Efficiency"),(5,"Balanced"),(6,"Performance"),(3,"Exit")] {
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
        let _=SetWindowsHookExW(13,Some(open_chord_hook),instance,0);
        let mut data:IconData=std::mem::zeroed();
        data.size=std::mem::size_of::<IconData>() as u32;data.window=window;data.id=1;data.flags=7;data.message=0x8001;data.icon=icon;
        let tip=wide("PulsePanel - Ctrl+Alt+O toggles overlay");data.tip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(0,&data);
        RegisterHotKey(window,1,0x4003,0x4F);
        if RegisterHotKey(window,8,0x4002,0x51)==0 {notify("Ctrl+Q is unavailable because another application has registered it.");}
    });
}
pub fn command()->u32 {COMMAND.swap(0,Ordering::AcqRel)}
pub fn notify(message:&str) {unsafe {
    let name=wide("RustyMonitorTray");let mut data:IconData=std::mem::zeroed();
    data.size=std::mem::size_of::<IconData>() as u32;data.window=FindWindowW(name.as_ptr(),name.as_ptr());data.id=1;data.flags=0x10;data.info_flags=1;
    for (dest,src) in data.info.iter_mut().take(255).zip(message.encode_utf16()){*dest=src;}
    for (dest,src) in data.title.iter_mut().zip("PulsePanel".encode_utf16()){*dest=src;}
    Shell_NotifyIconW(1,&data);
}}
pub fn shutdown() {unsafe {
    let name=wide("RustyMonitorTray");
    let mut data:IconData=std::mem::zeroed();
    data.size=std::mem::size_of::<IconData>() as u32;
    data.window=FindWindowW(name.as_ptr(),name.as_ptr());data.id=1;
    Shell_NotifyIconW(2,&data);
}}
