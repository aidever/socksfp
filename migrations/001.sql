-- UTC unix seconds and decimal bytes. Released subscriptions remain in the
-- ledger so earlier usage is never charged to a replacement subscription.
CREATE TABLE users(
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 external_id TEXT UNIQUE, name TEXT NOT NULL, note TEXT NOT NULL DEFAULT '',
 enabled INTEGER NOT NULL DEFAULT 1, metadata TEXT NOT NULL DEFAULT '{}',
 version INTEGER NOT NULL DEFAULT 1, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
) STRICT;
CREATE TABLE egresses(
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 external_id TEXT UNIQUE, name TEXT NOT NULL UNIQUE, note TEXT NOT NULL DEFAULT '',
 pool TEXT NOT NULL DEFAULT '', interface TEXT NOT NULL,
 local_ip TEXT NOT NULL UNIQUE, public_ip TEXT UNIQUE,
 capacity INTEGER NOT NULL DEFAULT 1 CHECK (capacity >= 1),
 quota_bytes INTEGER NOT NULL DEFAULT 0 CHECK(quota_bytes>=0),
 cycle TEXT NOT NULL DEFAULT 'monthly' CHECK(cycle IN ('daily','monthly','never')),
 up_mbps INTEGER NOT NULL DEFAULT 0, down_mbps INTEGER NOT NULL DEFAULT 0,
 max_connections INTEGER NOT NULL DEFAULT 0,
 enabled INTEGER NOT NULL DEFAULT 1, metadata TEXT NOT NULL DEFAULT '{}',
 version INTEGER NOT NULL DEFAULT 1, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
) STRICT;
CREATE TABLE subscriptions(
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 external_id TEXT UNIQUE, name TEXT NOT NULL, note TEXT NOT NULL DEFAULT '',
 user_id INTEGER NOT NULL REFERENCES users(id),
 egress_id INTEGER NOT NULL REFERENCES egresses(id),
 expires_at INTEGER NOT NULL DEFAULT 0,
 carry_bytes INTEGER NOT NULL DEFAULT 0,
 quota_bytes INTEGER NOT NULL DEFAULT 0 CHECK(quota_bytes>=0),
 cycle TEXT NOT NULL DEFAULT 'monthly' CHECK(cycle IN ('daily','monthly','never')),
 up_mbps INTEGER NOT NULL DEFAULT 0, down_mbps INTEGER NOT NULL DEFAULT 0,
 max_connections INTEGER NOT NULL DEFAULT 0,
 allow_udp INTEGER NOT NULL DEFAULT 0, allow_from TEXT NOT NULL DEFAULT '',
 enabled INTEGER NOT NULL DEFAULT 1, released_at INTEGER, metadata TEXT NOT NULL DEFAULT '{}',
 version INTEGER NOT NULL DEFAULT 1, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX slots ON subscriptions(egress_id,released_at);
CREATE INDEX ownership ON subscriptions(user_id);
CREATE TRIGGER allocate BEFORE INSERT ON subscriptions
 WHEN (SELECT count(*) FROM subscriptions WHERE egress_id=NEW.egress_id AND released_at IS NULL)
 >= (SELECT capacity FROM egresses WHERE id=NEW.egress_id)
 BEGIN SELECT RAISE(ABORT,'no capacity'); END;
CREATE TRIGGER reassign BEFORE UPDATE OF egress_id ON subscriptions
 WHEN OLD.egress_id != NEW.egress_id AND
 (SELECT count(*) FROM subscriptions WHERE egress_id=NEW.egress_id AND released_at IS NULL)
 >= (SELECT capacity FROM egresses WHERE id=NEW.egress_id)
 BEGIN SELECT RAISE(ABORT,'no capacity'); END;
CREATE TRIGGER resize BEFORE UPDATE OF capacity ON egresses
 WHEN NEW.capacity < (SELECT count(*) FROM subscriptions WHERE egress_id=OLD.id AND released_at IS NULL)
 BEGIN SELECT RAISE(ABORT,'occupied'); END;
CREATE TABLE accounts(
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 subscription_id INTEGER NOT NULL REFERENCES subscriptions(id),
 profile TEXT NOT NULL CHECK(profile IN ('windows','apple','android','linux')),
 username TEXT UNIQUE NOT NULL, secret BLOB NOT NULL,
 enabled INTEGER NOT NULL DEFAULT 1, version INTEGER NOT NULL DEFAULT 1,
 UNIQUE(subscription_id,profile)
) STRICT;
CREATE TABLE traffic(
 hour INTEGER NOT NULL, account_id INTEGER NOT NULL,
 subscription_id INTEGER NOT NULL, egress_id INTEGER NOT NULL,
 up INTEGER NOT NULL, down INTEGER NOT NULL,
 PRIMARY KEY(hour,account_id,egress_id)
) STRICT;
CREATE INDEX bill ON traffic(subscription_id,hour);
CREATE INDEX bandwidth ON traffic(egress_id,hour);
CREATE TABLE credits(
 subscription_id INTEGER NOT NULL REFERENCES subscriptions(id),
 period INTEGER NOT NULL, bytes INTEGER NOT NULL,
 PRIMARY KEY(subscription_id,period)
) STRICT;
CREATE TABLE api_keys(
 id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
 scope TEXT NOT NULL CHECK(scope IN ('read','operator')),
 digest BLOB NOT NULL UNIQUE, created_at INTEGER NOT NULL
) STRICT;
CREATE TABLE events(
 id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL,
 actor TEXT NOT NULL, kind TEXT NOT NULL, resource_id INTEGER NOT NULL,
 data TEXT NOT NULL DEFAULT '{}', delivery TEXT NOT NULL,
 attempts INTEGER NOT NULL DEFAULT 0, next_attempt INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX outbox ON events(delivery,next_attempt);
CREATE TABLE transitions(
 resource TEXT PRIMARY KEY, state TEXT NOT NULL, period INTEGER NOT NULL
) STRICT;
CREATE TABLE idempotency(
 key TEXT PRIMARY KEY, digest BLOB NOT NULL, result TEXT NOT NULL, created_at INTEGER NOT NULL
) STRICT;
PRAGMA user_version = 1;
