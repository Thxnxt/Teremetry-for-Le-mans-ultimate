# Teremety

## 0.4.2 · Backlog รอทดสอบในเกม
- Spa ตรวจ HUD ใน Borderless, Show HUD, โปรไฟล์ Race, LMU_Data ตอนลงรถและกลับเมนู เพิ่มชื่อสนามและสถานะหน้าต่างใน log
- ตรวจ Ctrl+Shift+H/E ชนเมื่อเปิด Portable กับรุ่นติดตั้งพร้อมกัน รวมถึงการกลับจากถาดระบบและการจำตำแหน่ง
- ทำซ้ำ spike ที่พบเป็นครั้งคราว ตรวจหน่วยความจำระยะยาว และผลต่อ FPS ภายหลัง
- ทดสอบ Windows MSVC, signed updater และการย้ายค่าตั้งเดิมก่อนปล่อยจริง

## 0.5.0-dev · Race Engineer
- M1 ตรวจเวลาและ sector ตรงเส้นชัย, รอบถูกตัด, เข้าออกพิต, รีสตาร์ตเซสชัน และ PB ต่อรถและสนาม
- M2 พัฒนา Fuel Strategy, Pit Window, Rejoin และ Undercut / Overcut บน branch codex/v0.5-strategy ไม่มีการปล่อยรุ่นใหม่
- M2 รอเทส LMU ทั้งแบบจำกัดรอบและจับเวลา ตรวจ lap limit, leader +1, ตัดรอบธงเหลืองและรอบพิต, VE และการเติมจริง, การวัดเวลาผ่านพิต, กติกา GTE, gap รถต่างรอบและตำแหน่งหลังพิต
- M3 เสนอ Session Recording & Telemetry Replay เพื่อเล่นซ้ำเหตุการณ์และเทียบคำแนะนำกับผลจริง แล้วต่อด้วย Tyre Degradation & Stint Analysis

## ตรวจจากไฟล์เรซจริงก่อนปล่อย
- ตรวจ Leader +1 Lap ไม่บวกซ้ำกับ ceil ตอนหมดเวลา
- ตรวจประวัติ clean pace ตอน P1 เข้าพิตแล้วเปลี่ยนผู้นำ
- ตรวจ TTL ของ Gap ที่คงไว้สองตัวอย่างก่อนแสดง N/A
- รอตรวจ Windows MSVC CI และรูปแบบทศนิยม .00 ใน src/lib/report.ts
