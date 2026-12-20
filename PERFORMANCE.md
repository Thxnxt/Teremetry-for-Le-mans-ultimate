# Teremety · Performance Debug Recorder

## บันทึกระหว่างขับ

1. ปิด Teremety รุ่นเดิมจากถาดระบบด้วย Quit ก่อนเปิดชุดทดสอบ เพื่อให้ลงทะเบียนคีย์ลัดได้ครบ แตก ZIP ทั้งโฟลเดอร์และเก็บ WebView2Loader.dll ข้าง Teremety.exe
2. ใน Settings เลือก Refresh Rate 30 หรือ 60 Hz และเปิด Telemetry Inputs ใน Overlays
3. ใน Diagnostics ใส่ Scenario label, Track, Car, AI cars, Weather และ Notes เลือก Countdown 5 วินาทีหรือ Off และระยะเวลา 30, 60, 180 วินาทีหรือ Manual Stop ชื่อรอบเป็นป้ายกำกับเท่านั้น
4. ทดสอบจำลองโดยเปิด Demo Mode ทดสอบจริงโดยปิด Demo และตรวจว่า LMU_Data เป็น live ใช้เกมแบบ Borderless จากนั้นกด Show HUD
5. กด Ctrl+Shift+D ในเกมเพื่อเริ่มหรือหยุด ดู Ready และ REC มุมขวาบน หากคีย์ลัดถูกใช้ ให้กด Start Recording ใน Diagnostics แล้ว Show HUD ก่อนหมดเวลานับถอยหลัง
6. แอปบันทึก JSON และ Markdown เมื่อจบรอบ กลับผ่านไอคอนถาดระบบ เลือก Diagnostics > Open Reports Folder ตำแหน่งไฟล์คือ %LOCALAPPDATA%/Teremety/debug-reports/ ชื่อไฟล์ใช้เวลา UTC
7. หลังจบรอบ เปิด Game metrics แนบ PresentMon CSV ที่ตัดช่วงเวลาให้ตรงกันและมีเพียงโปรเซสและ swap chain เดียว หรือกรอกค่าด้วยมือ แล้วกด Export Report เพื่อปรับไฟล์คู่เดิม ทำก่อนเริ่มรอบถัดไป ข้อมูลภายนอกจะล้างเมื่อเริ่มรอบใหม่
8. ส่งไฟล์ .json เพื่อวิเคราะห์รายวินาทีและ .md เพื่ออ่านสรุป หรือกด Copy Markdown Summary ตรวจ Notes และชื่อ stream ก่อนแชร์ Clear comparison ล้างรายการในหน่วยความจำเท่านั้น

## อ่านผล

- HUD Hz นับ Canvas ของหน้าต่าง overlay เฉพาะ ไม่รวมการ์ดใน Launcher และรวมเวลาที่ซ่อน HUD ในตัวหาร ค่าศูนย์เมื่อ Inputs ปิดเป็นผลที่คาดไว้ ดูจำนวนวินาทีที่ซ่อนประกอบ
- วัดระยะระหว่างการวาดด้วย performance.now() ตัดช่วงหยุดเมื่อถอด widget ออก สรุปด้วย histogram ช่องละ 0.1 ms และ ring buffer 512 ช่วงต่อ sample เกณฑ์ spike ซ้อนกัน ที่ 30 Hz ช่วง ≥33 ms เกิดได้ตามปกติ
- CPU คิดเทียบเวลารวมทุก logical core รวม WebView2 ตามสาย parent PID ของแอปนี้เท่านั้น Working set อาจรวมหน้าหน่วยความจำที่แชร์กัน ตัวนับ CPU อาจอ่านเป็น 0 ในรอบสั้น ตรวจ cycles เพิ่มเติม ค่า null หมายถึงไม่มีตัวอย่างที่ใช้ได้
- GPU ใช้ engine ที่ทำงานหนักสุดของระบบผ่าน PDH ไม่ใช่ GPU ของ LMU โดยเฉพาะ ไม่มีการ hook หรือ inject เกม
- เวลา callback ไม่รวมงานทั้งหมดของ WebView2 และอาจซ้อนกับ long tasks ค่าต้นทุน Recorder ประมาณจากเวลาเก็บตัวอย่างฝั่ง Rust และ JS รวมเวลารอ PDH ไม่รวมส่งข้อมูลและเขียนไฟล์ ไม่มี timer ของ Recorder ตอน Idle
- Demo จำลองใน UI ค่าอ่าน LMU และจำนวน IPC telemetry ปกติเป็น 0 แยกจาก FPS เกมที่ต้องมาจาก CSV หรือกรอกเอง ค่า low คิดจาก 1000 หารเวลาเฟรมเฉลี่ยของกลุ่มที่ช้าที่สุด ปัดจำนวนเฟรมขึ้น
- เปรียบเทียบโดยใช้สนาม รถ จำนวนคู่แข่ง และอากาศเดิม อุ่นเครื่องก่อนอัด ทำซ้ำอย่างน้อย 3 ครั้งต่อโหมด หากต้องการ baseline ที่ปิด Teremety ให้ใช้ PresentMon ภายนอกเท่านั้น

## ตรวจโค้ดบน Windows

~~~powershell
npm.cmd ci
npm.cmd run check
npm.cmd run build
node --experimental-strip-types --test tools/presentmon.test.mjs
Push-Location src-tauri
cargo check --locked
Pop-Location
cargo test --locked -p lmu-telemetry
git diff --check
~~~
