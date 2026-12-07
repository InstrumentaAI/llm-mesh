ALTER TABLE providers
ADD CONSTRAINT providers_name_no_catalog_separator
CHECK (STRPOS(name, '/') = 0);
