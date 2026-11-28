-- AI 对话不再存档（只保留本次会话）。早期存下的都是测试数据，一并清除。
-- 只删对话存档写入的行（都带 request_key）；更早的旧记录在加列时被默认标成 'ai'，保留。
DELETE FROM history WHERE origin = 'ai' AND request_key IS NOT NULL;
