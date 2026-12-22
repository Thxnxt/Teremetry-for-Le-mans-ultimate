# Teremety M3 · Session Replay

เปิด Teremety.exe พร้อม WebView2Loader.dll จากโฟลเดอร์เดียวกัน ปิดรุ่นเก่าก่อนเพื่อเลี่ยงคีย์ลัดชน

## ทดลองโดยไม่เปิด LMU

1. เลือก Replay → Play Monza demo ระบบเตรียมไฟล์ครั้งแรกแล้วเปิดในสถานะ Pause
2. กด Play เลือกความเร็ว 0.25× ถึง 4× หรือหยุดแล้วกด Step เพื่อเลื่อนตามคาบตัวอย่าง
3. เลื่อน Timeline หรือเลือกเหตุการณ์ในแถบเวลา ดู Overlay ทั้งเจ็ดตัวในหน้า Replay
4. กด Compare laps เลือกสองรอบใน Analysis และกด Replay เพื่อกลับ
5. เลือก Export เพื่อคัดลอกไฟล์ .trm ไปยัง Downloads กด Exit Replay เพื่อกลับไปใช้ข้อมูลสด

## เก็บเรซจริง

- ปิด Demo Mode และรอ LMU Live กับข้อมูล scoring แล้วกด Start Recording ใน Replay หรือเปิด Auto-record when LMU is Live ซึ่งปิดไว้ตอนเริ่ม
- กด Show HUD เพื่อขับตามปกติ เปิด Launcher จากถาดระบบ กลับไป Replay แล้วกด Stop Recording ก่อนเปลี่ยนสนามหรือออกจากเกม
- Auto-record เริ่มเมื่อ Live พร้อมข้อมูลรถ ถ้าหลุดไม่ถึง 20 วินาทีจะใช้ไฟล์เดิม หากขาด Live ครบ 20 วินาทีหรือเปลี่ยนเซสชัน สนาม รถ หรือเวลาเซสชันย้อนเกิน 1 วินาที ระบบจะปิดไฟล์และพร้อมเริ่มไฟล์ใหม่เมื่อ Live กลับมา
- หากกด Stop Recording เองจะไม่เริ่มซ้ำทันทีขณะยัง Live ต่อเนื่อง เมื่อเลือก Quit จาก Tray หรือแอปได้รับเหตุการณ์ออกตามปกติ ระบบจะระบายคิว Rust และ sync ไฟล์ก่อนออก การบังคับปิดโปรเซสอาจเสียบล็อกท้าย
- ไฟล์อยู่ใน %LOCALAPPDATA%/Teremety/sessions/ ปุ่ม Import คัดลอกไฟล์เข้าคลัง Delete ต้องกดยืนยันอีกครั้ง
- ไฟล์มีชื่อนักขับและข้อมูลคู่แข่ง ตรวจสอบก่อนส่งต่อ

## รูปแบบและขอบเขต

TRM v1 เริ่มด้วย TEREM03 และ LF ตามด้วยความยาวและ JSON metadata จำนวนเต็มในกรอบไฟล์เป็น u32 little-endian
แต่ละบล็อกมีความยาวดัชนีและความยาว payload ตามด้วยดัชนี JSON, payload JSON บีบอัด zlib และ DONE
ดัชนีเก็บเวลา เหตุการณ์ จุดตัวอย่างรอบ และกลยุทธ์ เปิดไฟล์โดยสแกนดัชนี แล้วค้นหาเวลาด้วย binary search และคลายข้อมูลช่วงสั้น
ตัวอย่างอินพุตบันทึกเวลาเป็น ms ความเร็วและมุมพวงมาลัยละเอียด 0.1 คันเร่ง เบรก คลัตช์ละเอียด 0.001 และรวม ABS/TC เป็นบิต
เป้าหมายอินพุต 30/60 Hz ตาม Settings ตอนเริ่ม ข้อมูลเรซและการทำนายประมาณ 2 Hz การขาดข้อมูลอาจเกิดเมื่อระบบไม่ส่งเฟรม
ไฟล์ใหม่ยังใช้ TRM v1 โดยเพิ่ม inputFormat = 2 ใน metadata คงช่องเดิม 0–7 และต่อท้าย 8–11 เป็น lap_dist หน่วยเซนติเมตร, lap_number เริ่มที่ 1, lap_time หน่วยมิลลิวินาที และ sector
แพ็กเก็ตที่อ่านตำแหน่งไม่ได้ยังมี 8 ช่อง ข้อมูลตำแหน่งสดมาจาก scoring ใน LMU_Data จึงอาจซ้ำหากเกมส่งช้ากว่า Inputs
Analysis อ่านอินพุตครั้งละไม่เกิน 96 บล็อก แยกตามเลขรอบก่อน resample ทุก 5 เมตร ใช้สูงสุด 120 รอบ ถ้าไฟล์เก่าหรือข้อมูลความถี่สูงไม่ครบทั้งรอบ จะใช้ Snapshot ประมาณ 2 Hz ของรอบนั้นเมื่อมีข้อมูลครบ
Live Delta ใน Replay อ้างอิงรอบสมบูรณ์ที่ valid รอบแรกของไฟล์ ไม่มีการเขียน PB จาก Replay
Pit loss ประเมินจากเวลาที่ผ่านไปลบระยะทางคูณ pace น้ำมันที่สังเกตเป็นผลต่างสุทธิ
Undercut แสดงผลต่างช่องว่างเมื่อเห็นคู่แข่งเป้าหมายจอดครบภายในสามรอบ หากไม่มีข้อมูลพอจะแสดง N/A
หมุด Overtake ต้องพบคู่แข่ง ID เดิมที่สลับอันดับจริง ผู้เล่นและคู่แข่งต้องอยู่นอกพิตทั้งสองตัวอย่าง จำนวนครั้งที่เข้าพิตต้องไม่เปลี่ยน เป็นการอนุมานจาก scoring จึงยังอาจได้รับผลจากการปรับอันดับของเกม
หยุดเมื่อถึง 250 MB หรือพื้นที่ว่างต่ำกว่า 512 MiB ข้อมูลที่ยังไม่เขียนลงดิสก์อาจหายได้เมื่อโปรแกรมปิดกะทันหัน

## ขนาดไฟล์จาก Demo บน WebView2

| ตัวอย่าง | เวลา | ไบต์ | MB ต่อชั่วโมงโดยประมาณ |
|---|---:|---:|---:|
| Monza 30 Hz เดิม | 466 s | 2,628,303 | 20.30 |
| Monza 30 Hz inputFormat 2 | 466 s | 2,739,170 | 21.16 |
| Demo 60 Hz inputFormat 2 | 30.507 s | 202,287 | 23.87 |

ใช้ MB ฐานสิบ ขนาดไฟล์จริงขึ้นกับจำนวนรถและลักษณะข้อมูล ตัวอย่าง 60 Hz เป็นการวัดช่วงสั้น 1,831 จุด ยังไม่ใช่เรซสดหนึ่งชั่วโมง

## Beta 2 · Spa validation

- Quit the installed Beta 1 via its tray menu before running the test copy. Keep WebView2Loader.dll beside the portable executable.
- Ctrl+Shift+T opens the launcher. Ctrl+Shift+R starts or stops session recording. Ctrl+Shift+D still controls performance diagnostics. Check for shortcut conflicts before driving.
- In Qualifying, start before a flying lap. Record through two clean laps and a return to the garage. Review the session in Replay and compare the recorded raw flags against the in-game display.
- New frames include race.rawFlags with gamePhase, yellowFlagState, sectorFlag, underYellow, vehicleFlag, countLapFlag, lapInvalidated and inGarageStall. These are scoring snapshots, not a complete record of short transitions.
- Beta 1 files keep original flags and validity. Replay reclassifies qualifying improvements and identifiable garage resets in memory. No original file or personal best is rewritten.
- Verify a real local yellow, a full-course caution and a clear lap before publishing. Confirm recorded packet frequency with the HUD active and hidden.
