//! Two languages, one lookup table.
//!
//! `t(lang, key)` never panics and never returns an empty string: an unknown key
//! comes back as the key itself, which shows up immediately during development.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    En,
    Th,
}

impl Lang {
    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Th => "ไทย",
        }
    }
}

pub fn t(lang: Lang, key: &str) -> &'static str {
    match lang {
        Lang::En => en(key).unwrap_or_else(|| leak(key)),
        Lang::Th => th(key).or_else(|| en(key)).unwrap_or_else(|| leak(key)),
    }
}

/// A missing key becomes visible instead of silently blank. Only ever hit in
/// development, so the small leak is acceptable and bounded by the key count.
fn leak(key: &str) -> &'static str {
    Box::leak(format!("?{key}").into_boxed_str())
}

fn en(key: &str) -> Option<&'static str> {
    Some(match key {
        "tagline" => "stretched resolution, without the registry tour",
        "nav.home" => "Quick play",
        "nav.custom" => "Custom",
        "nav.profiles" => "Profiles",
        "nav.settings" => "Settings",

        "home.display" => "DISPLAY",
        "home.current" => "Running now",
        "home.native" => "Panel native",
        "home.stretch" => "Stretch",
        "home.presets" => "One-click presets",
        "home.presets.sub" => "Pick one. The display switches and asks you to confirm.",
        "home.apply" => "APPLY",
        "home.applying" => "Switching…",
        "home.launch" => "Apply + launch VALORANT",
        "home.restore" => "Back to native",
        "home.keep_title" => "Can you read this?",
        "home.keep_body" => "Keeping these settings in",
        "home.keep" => "Keep it",
        "home.revert" => "Undo",
        "home.in_game" => "In-game: set the same resolution and Fullscreen",

        "preset.classic" => "Classic stretch",
        "preset.sharp" => "Sharp stretch",
        "preset.max" => "Max stretch",
        "preset.wide43" => "Tall models",
        "preset.soft" => "Soft stretch",
        "preset.native" => "Native",
        "preset.classic.note" => "The 4:3 most pros use",
        "preset.sharp.note" => "4:3 with more pixels",
        "preset.max.note" => "Widest models, lowest load",
        "preset.wide43.note" => "5:4, even wider models",
        "preset.soft.note" => "16:10, a gentle stretch",
        "preset.native.note" => "No stretch, full sharpness",

        "custom.title" => "Build your own",
        "custom.sub" => "Any resolution your panel reports, any refresh rate it allows.",
        "custom.resolution" => "Resolution",
        "custom.refresh" => "Refresh rate",
        "custom.scaling" => "Scaling",
        "custom.preview" => "What the panel will do",
        "custom.preview.panel" => "your panel",
        "custom.preview.image" => "game image",
        "custom.save" => "Save as profile",
        "custom.name_hint" => "Profile name",
        "custom.unsupported" => "The display does not report this pair",
        "custom.common" => "Common stretched modes",

        "scaling.stretched" => "Stretched",
        "scaling.aspect" => "Keep aspect",
        "scaling.centered" => "Centered",
        "scaling.default" => "Driver default",
        "scaling.stretched.note" => "Fills the whole panel. This is true stretched.",
        "scaling.aspect.note" => "Black bars left and right.",
        "scaling.centered.note" => "Small image in the middle, black all round.",
        "scaling.default.note" => "Whatever the GPU driver decides.",

        "profiles.title" => "Saved profiles",
        "profiles.sub" => "Your own presets, applied with one click.",
        "profiles.empty" => "Nothing saved yet. Build a mode in Custom and press Save as profile.",
        "profiles.apply" => "Apply",
        "profiles.delete" => "Delete",
        "profiles.add_current" => "Save what is running now",

        "settings.title" => "Settings",
        "settings.language" => "Language",
        "settings.motion" => "Motion",
        "settings.reduce_motion" => "Reduce motion",
        "settings.reduce_motion.note" => "Turn animation off entirely.",
        "settings.persist" => "Keep the mode after reboot",
        "settings.persist.note" => "Off is safer: Windows restores your desktop mode on the next boot.",
        "settings.restore" => "Restore when the game closes",
        "settings.restore.note" => "Puts the desktop back to native after VALORANT exits.",
        "settings.auto_revert" => "Undo timer",
        "settings.auto_revert.note" => "If you do not confirm, the old mode comes back.",
        "settings.scaling_write" => "Set Windows scaling on apply",
        "settings.scaling_write.note" => "Needs administrator once. Without it a 4:3 mode stays pillarboxed.",
        "settings.riot" => "Riot Client",
        "settings.riot.detect" => "Detect",
        "settings.riot.missing" => "not found - type the path to RiotClientServices.exe",
        "settings.admin" => "Administrator",
        "settings.admin.yes" => "running elevated",
        "settings.admin.no" => "not elevated",
        "settings.elevate" => "Restart as administrator",
        "settings.how" => "How this works",
        "settings.how.1" => "1. Windows is told to stretch instead of pillarbox (one registry value per monitor layout).",
        "settings.how.2" => "2. The desktop mode is set to your stretched resolution at the best refresh rate.",
        "settings.how.3" => "3. In VALORANT, pick the same resolution with Fullscreen. Nothing is injected into the game.",

        "status.ready" => "Ready",
        "status.applied" => "Applied",
        "status.kept" => "Kept",
        "status.reverted" => "Reverted",
        "status.failed" => "Failed",
        "status.needs_admin" => "Administrator needed",
        "status.game_running" => "VALORANT is running",
        "status.game_closed" => "VALORANT closed - desktop restored",
        "status.launching" => "Starting the Riot Client…",
        "status.scaling_set" => "Windows scaling set to stretched",
        "status.no_display" => "No display found",

        "tip.nvidia" => "NVIDIA: if it is still pillarboxed, set Display > Adjust desktop size and position > Scaling: Full-screen, performed on GPU, and tick Override.",
        "tip.amd" => "AMD: Adrenalin > Display > GPU Scaling on, Scaling Mode: Full panel.",
        "tip.intel" => "Intel: Graphics Command Center > Display > Scale: Stretch, Maintain display scaling off.",
        "tip.unknown" => "If the image stays pillarboxed, enable full-panel GPU scaling in your driver control panel.",

        "common.on" => "On",
        "common.off" => "Off",
        "common.auto" => "Auto",
        "common.close" => "Close",
        "common.cancel" => "Cancel",
        "common.seconds" => "s",
        "common.admin_badge" => "ADMIN",
        _ => return None,
    })
}

fn th(key: &str) -> Option<&'static str> {
    Some(match key {
        "tagline" => "ยืดจอได้จริง ไม่ต้องแก้รีจิสทรีเอง",
        "nav.home" => "เล่นเลย",
        "nav.custom" => "ตั้งเอง",
        "nav.profiles" => "โปรไฟล์",
        "nav.settings" => "ตั้งค่า",

        "home.display" => "จอภาพ",
        "home.current" => "ใช้อยู่ตอนนี้",
        "home.native" => "ความละเอียดจริงของจอ",
        "home.stretch" => "การยืด",
        "home.presets" => "พรีเซ็ตกดครั้งเดียว",
        "home.presets.sub" => "เลือกอันเดียว จอจะเปลี่ยนให้ แล้วถามยืนยัน",
        "home.apply" => "ใช้เลย",
        "home.applying" => "กำลังเปลี่ยน…",
        "home.launch" => "ตั้งค่า + เปิด VALORANT",
        "home.restore" => "กลับเป็นของเดิม",
        "home.keep_title" => "ยังอ่านข้อความนี้ออกไหม",
        "home.keep_body" => "จะเก็บค่านี้ไว้ในอีก",
        "home.keep" => "เก็บไว้",
        "home.revert" => "ย้อนกลับ",
        "home.in_game" => "ในเกม: ตั้งความละเอียดเดียวกัน และเลือก Fullscreen",

        "preset.classic" => "ยืดมาตรฐาน",
        "preset.sharp" => "ยืดคมชัด",
        "preset.max" => "ยืดสุด",
        "preset.wide43" => "ตัวละครอ้วนขึ้น",
        "preset.soft" => "ยืดเบา ๆ",
        "preset.native" => "ของเดิม",
        "preset.classic.note" => "4:3 ที่โปรใช้กันมากที่สุด",
        "preset.sharp.note" => "4:3 แต่พิกเซลเยอะกว่า",
        "preset.max.note" => "ตัวกว้างสุด เครื่องทำงานเบาสุด",
        "preset.wide43.note" => "5:4 ตัวละครกว้างกว่าเดิมอีก",
        "preset.soft.note" => "16:10 ยืดแบบพอดี ๆ",
        "preset.native.note" => "ไม่ยืด ภาพคมที่สุด",

        "custom.title" => "ตั้งค่าเอง",
        "custom.sub" => "เลือกได้ทุกความละเอียดและทุกรีเฟรชเรตที่จอรองรับ",
        "custom.resolution" => "ความละเอียด",
        "custom.refresh" => "รีเฟรชเรต",
        "custom.scaling" => "โหมดการยืด",
        "custom.preview" => "ภาพที่จอจะแสดง",
        "custom.preview.panel" => "หน้าจอของคุณ",
        "custom.preview.image" => "ภาพในเกม",
        "custom.save" => "บันทึกเป็นโปรไฟล์",
        "custom.name_hint" => "ชื่อโปรไฟล์",
        "custom.unsupported" => "จอไม่ได้แจ้งว่ารองรับคู่นี้",
        "custom.common" => "โหมดยืดที่นิยม",

        "scaling.stretched" => "ยืดเต็มจอ",
        "scaling.aspect" => "คงสัดส่วน",
        "scaling.centered" => "ไว้กลางจอ",
        "scaling.default" => "ตามไดรเวอร์",
        "scaling.stretched.note" => "ยืดเต็มหน้าจอ นี่คือ true stretched",
        "scaling.aspect.note" => "มีแถบดำซ้ายขวา",
        "scaling.centered.note" => "ภาพเล็กอยู่กลางจอ ดำรอบด้าน",
        "scaling.default.note" => "ปล่อยให้ไดรเวอร์การ์ดจอตัดสินใจ",

        "profiles.title" => "โปรไฟล์ที่บันทึกไว้",
        "profiles.sub" => "พรีเซ็ตของคุณเอง กดครั้งเดียวใช้ได้เลย",
        "profiles.empty" => "ยังไม่มีโปรไฟล์ ไปหน้าตั้งเอง แล้วกดบันทึกเป็นโปรไฟล์",
        "profiles.apply" => "ใช้",
        "profiles.delete" => "ลบ",
        "profiles.add_current" => "บันทึกค่าที่ใช้อยู่",

        "settings.title" => "ตั้งค่า",
        "settings.language" => "ภาษา",
        "settings.motion" => "การเคลื่อนไหว",
        "settings.reduce_motion" => "ลดการเคลื่อนไหว",
        "settings.reduce_motion.note" => "ปิดแอนิเมชันทั้งหมด",
        "settings.persist" => "จำค่าไว้หลังรีสตาร์ต",
        "settings.persist.note" => "ปิดไว้ปลอดภัยกว่า เพราะวินโดวส์จะคืนค่าเดิมเมื่อเปิดเครื่องใหม่",
        "settings.restore" => "คืนค่าเมื่อปิดเกม",
        "settings.restore.note" => "กลับเป็นความละเอียดเดิมหลังออกจาก VALORANT",
        "settings.auto_revert" => "เวลานับถอยหลังย้อนกลับ",
        "settings.auto_revert.note" => "ถ้าไม่กดยืนยัน ระบบจะคืนค่าเดิมให้",
        "settings.scaling_write" => "ตั้งค่าการยืดของวินโดวส์ตอนกดใช้",
        "settings.scaling_write.note" => "ต้องใช้สิทธิ์แอดมินครั้งเดียว ถ้าไม่เปิด ภาพ 4:3 จะมีแถบดำ",
        "settings.riot" => "ไรออตไคลเอนต์",
        "settings.riot.detect" => "ค้นหา",
        "settings.riot.missing" => "ไม่พบ - พิมพ์ที่อยู่ของ RiotClientServices.exe",
        "settings.admin" => "สิทธิ์แอดมิน",
        "settings.admin.yes" => "กำลังรันแบบแอดมิน",
        "settings.admin.no" => "ยังไม่ได้รันแบบแอดมิน",
        "settings.elevate" => "เปิดใหม่แบบแอดมิน",
        "settings.how" => "โปรแกรมนี้ทำงานอย่างไร",
        "settings.how.1" => "1. บอกวินโดวส์ให้ยืดภาพแทนการใส่แถบดำ (แก้ค่าเดียวต่อการจัดเรียงจอ)",
        "settings.how.2" => "2. ตั้งความละเอียดเดสก์ท็อปเป็นค่าที่เลือก พร้อมรีเฟรชเรตสูงสุดที่ได้",
        "settings.how.3" => "3. ในเกมเลือกความละเอียดเดียวกันและโหมด Fullscreen ไม่มีการแก้ไขอะไรในตัวเกม",

        "status.ready" => "พร้อม",
        "status.applied" => "ใช้ค่าแล้ว",
        "status.kept" => "เก็บค่าไว้แล้ว",
        "status.reverted" => "ย้อนกลับแล้ว",
        "status.failed" => "ไม่สำเร็จ",
        "status.needs_admin" => "ต้องใช้สิทธิ์แอดมิน",
        "status.game_running" => "VALORANT กำลังทำงาน",
        "status.game_closed" => "ปิด VALORANT แล้ว คืนค่าเดสก์ท็อปให้เรียบร้อย",
        "status.launching" => "กำลังเปิดไรออตไคลเอนต์…",
        "status.scaling_set" => "ตั้งการยืดของวินโดวส์เป็นเต็มจอแล้ว",
        "status.no_display" => "ไม่พบจอภาพ",

        "tip.nvidia" => "NVIDIA: ถ้ายังมีแถบดำ ให้ไปที่ Display > Adjust desktop size and position > Scaling เลือก Full-screen, Perform scaling on GPU และติ๊ก Override",
        "tip.amd" => "AMD: Adrenalin > Display > เปิด GPU Scaling แล้วเลือก Scaling Mode เป็น Full panel",
        "tip.intel" => "Intel: Graphics Command Center > Display > Scale เลือก Stretch และปิด Maintain display scaling",
        "tip.unknown" => "ถ้าภาพยังมีแถบดำ ให้เปิดการยืดเต็มจอ (full panel) ในโปรแกรมไดรเวอร์การ์ดจอ",

        "common.on" => "เปิด",
        "common.off" => "ปิด",
        "common.auto" => "อัตโนมัติ",
        "common.close" => "ปิด",
        "common.cancel" => "ยกเลิก",
        "common.seconds" => " วิ",
        "common.admin_badge" => "แอดมิน",
        _ => return None,
    })
}
