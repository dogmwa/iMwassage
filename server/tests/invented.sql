-- A tiny Messages database with invented people, for the tests. Only the columns the importer reads.
CREATE TABLE handle(ROWID INTEGER PRIMARY KEY, id TEXT, service TEXT);
CREATE TABLE chat(ROWID INTEGER PRIMARY KEY, guid TEXT, style INTEGER, chat_identifier TEXT, service_name TEXT, display_name TEXT, properties BLOB);
CREATE TABLE chat_handle_join(chat_id INTEGER, handle_id INTEGER);
CREATE TABLE chat_message_join(chat_id INTEGER, message_id INTEGER, message_date INTEGER);
CREATE TABLE chat_recoverable_message_join(chat_id INTEGER, message_id INTEGER, delete_date INTEGER);
CREATE TABLE message_attachment_join(message_id INTEGER, attachment_id INTEGER);
CREATE TABLE attachment(ROWID INTEGER PRIMARY KEY, guid TEXT, filename TEXT, uti TEXT, mime_type TEXT, transfer_name TEXT, total_bytes INTEGER, is_sticker INTEGER, hide_attachment INTEGER, emoji_image_short_description TEXT);
CREATE TABLE message(ROWID INTEGER PRIMARY KEY, guid TEXT, text TEXT, service TEXT DEFAULT 'iMessage', handle_id INTEGER DEFAULT 0, destination_caller_id TEXT, subject TEXT,
  date INTEGER, date_read INTEGER DEFAULT 0, date_delivered INTEGER DEFAULT 0, is_from_me INTEGER DEFAULT 0, is_read INTEGER DEFAULT 1, item_type INTEGER DEFAULT 0, other_handle INTEGER DEFAULT 0,
  share_status INTEGER DEFAULT 0, share_direction INTEGER DEFAULT 0, group_title TEXT, group_action_type INTEGER DEFAULT 0, associated_message_guid TEXT, associated_message_type INTEGER DEFAULT 0,
  balloon_bundle_id TEXT, expressive_send_style_id TEXT, thread_originator_guid TEXT, thread_originator_part TEXT, date_edited INTEGER DEFAULT 0, associated_message_emoji TEXT,
  payload_data BLOB, message_summary_info BLOB, attributedBody BLOB);
INSERT INTO handle VALUES(1,'+33639980412','iMessage'),(2,'camille@example.com','iMessage'),(3,'+33639986133','iMessage'),(4,'38000','SMS');
INSERT INTO chat VALUES(1,'any;-;+33639980412',45,'+33639980412','iMessage',NULL,NULL),(2,'any;-;camille@example.com',45,'camille@example.com','iMessage',NULL,NULL),
  (3,'any;+;chat1',43,'chat1','iMessage','Raclette 🧀',NULL),(4,'any;-;38000',45,'38000','SMS',NULL,NULL);
INSERT INTO chat_handle_join VALUES(1,1),(2,2),(3,1),(3,3),(4,4);
CREATE TEMP TABLE t AS SELECT (CAST(strftime('%s','now') AS INTEGER)-978307200)*1000000000 AS now, 60000000000 AS minute;
INSERT INTO message(ROWID,guid,text,handle_id,is_from_me,date,date_read) SELECT 1,'M-1','Tu rentres à quelle heure ?',1,0,now-300*minute,0 FROM t
  UNION ALL SELECT 2,'00000000-0000-4000-8000-000000000002','Vers 19 h',1,1,now-296*minute,now-295*minute FROM t
  UNION ALL SELECT 3,'M-3','Regarde https://librairie.example/tome-2?a=1&b=2 <b>et dis-moi</b>',2,0,now-200*minute,0 FROM t
  UNION ALL SELECT 4,'M-4',char(65532),1,0,now-190*minute,0 FROM t
  UNION ALL SELECT 5,'M-5',char(65532),1,1,now-180*minute,0 FROM t
  UNION ALL SELECT 6,'M-6','On dit 19 h 30 ?',3,0,now-100*minute,0 FROM t
  UNION ALL SELECT 8,'M-8','Parfait',0,1,now-90*minute,0 FROM t;
INSERT INTO message(ROWID,guid,text,handle_id,is_from_me,date,associated_message_guid,associated_message_type) SELECT 9,'M-9','A adoré',1,0,now-294*minute,'p:0/00000000-0000-4000-8000-000000000002',2000 FROM t;
INSERT INTO message(ROWID,guid,text,handle_id,is_from_me,date,thread_originator_guid,thread_originator_part) SELECT 10,'M-10','Oui, 19 h pile',1,0,now-50*minute,'00000000-0000-4000-8000-000000000002','0:0:9' FROM t;
INSERT INTO message(ROWID,guid,text,handle_id,is_from_me,date,expressive_send_style_id) SELECT 11,'M-11','Bravo !',1,0,now-40*minute,'com.apple.messages.effect.CKConfettiEffect' FROM t;
INSERT INTO message(ROWID,guid,handle_id,date,item_type,group_title) SELECT 12,'M-12',3,now-110*minute,2,'Raclette 🧀' FROM t;
INSERT INTO message(ROWID,guid,text,service,handle_id,is_read,date) SELECT 13,'M-13','Votre colis arrive demain.','SMS',4,0,now-10*minute FROM t;
INSERT INTO chat_message_join SELECT CASE WHEN ROWID IN (6,8,12) THEN 3 WHEN ROWID=3 THEN 2 WHEN ROWID=13 THEN 4 ELSE 1 END, ROWID, date FROM message;
INSERT INTO attachment VALUES(1,'F-PHOTO','~/Library/Messages/Attachments/aa/01/F-PHOTO/ciel.heic','public.heic','image/heic','ciel.heic',1000,0,0,NULL),
  (2,'F-VOIX','~/Library/Messages/Attachments/ab/02/F-VOIX/Audio Message.caf','com.apple.coreaudio-format',NULL,'Audio Message.caf',1000,0,0,NULL);
INSERT INTO message_attachment_join VALUES(4,1),(5,2);
