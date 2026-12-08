-- A hub's owner asks an outdated node to run the hub's version: the request holds until the node
-- connects with that version, or the owner asks again.
ALTER TABLE hub_nodes ADD COLUMN update_requested_at TEXT;
ALTER TABLE hub_nodes ADD COLUMN update_requested_by TEXT;

-- A ban a node holds for its hub, under the hub's code. The hub sends the bans it holds on every
-- server; one it no longer sends is lifted here, by the hub. The node's staff cannot lift or change
-- it: the hub's can, at the hub.
ALTER TABLE ban ADD COLUMN from_hub INTEGER NOT NULL DEFAULT 0 CHECK (from_hub IN (0, 1));
CREATE INDEX ban_from_hub ON ban (code) WHERE from_hub = 1;

-- The hub's view of every node's audit log goes by time, latest first.
CREATE INDEX hub_node_audit_at ON hub_node_audit (at);
