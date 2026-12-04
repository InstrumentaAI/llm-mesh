ALTER TABLE models
ADD CONSTRAINT models_name_no_catalog_separator
CHECK (STRPOS(name, '/') = 0);

ALTER TABLE models
ADD COLUMN catalog_name TEXT;

UPDATE models AS m
SET catalog_name = p.name || '/' || m.name
FROM providers AS p
WHERE p.id = m.provider_id;

ALTER TABLE models
ALTER COLUMN catalog_name SET NOT NULL,
ADD CONSTRAINT models_catalog_name_unique UNIQUE (catalog_name),
ADD CONSTRAINT models_catalog_name_format CHECK (
    catalog_name ~ '^[^/]+/[^/]+$'
);
