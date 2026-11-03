-- The gateway parses model_type into a fixed set of values and refuses to load the model catalog
-- if any row holds another value. Enforce the same set here so a bad row is rejected on insert
-- instead of taking the catalog down when the gateway next loads it.
ALTER TABLE models
    DROP CONSTRAINT models_type_not_empty,
    ADD CONSTRAINT models_type_known CHECK (model_type IN ('chat', 'embedding'));
