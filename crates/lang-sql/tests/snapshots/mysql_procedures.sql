# A MySQL script with its own delimiter.
CREATE TABLE `t` (
  `id` int unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(20) CHARACTER SET utf8mb4 DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `name_idx` (`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

DELIMITER $$
CREATE DEFINER=`root`@`localhost` PROCEDURE fill(IN n INT)
BEGIN
  DECLARE i INT DEFAULT 0;
  DECLARE done INT DEFAULT FALSE;
  DECLARE CONTINUE HANDLER FOR NOT FOUND SET done = TRUE;
  label1: WHILE i < n DO
    INSERT INTO t (name) VALUES (CONCAT('n', i));
    SET i = i + 1;
    IF i > 100 THEN
      LEAVE label1;
    END IF;
  END WHILE label1;
  SELECT COUNT(*) INTO @c FROM t;
END$$
DELIMITER ;

INSERT INTO t (id, name) VALUES (1, "x") ON DUPLICATE KEY UPDATE name = VALUES(name);
SELECT * FROM t USE INDEX (name_idx) WHERE name = 'a' LIMIT 10, 20;
