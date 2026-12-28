from neon_ai import __doc__


def test_package_is_importable():
    assert __doc__ is not None



def test_model_catalogue_metadata_is_packaged():
    from importlib.resources import files

    catalogue = files("neon_ai").joinpath("data/models.json")
    schema = files("neon_ai").joinpath("data/model-catalogue-v1.schema.json")
    registry_schema = files("neon_ai").joinpath("data/installed-model-registry-v1.schema.json")

    assert catalogue.is_file()
    assert schema.is_file()
    assert registry_schema.is_file()
