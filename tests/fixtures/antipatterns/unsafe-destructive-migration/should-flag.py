def upgrade():
    op.drop_table("legacy_users")  # expect: unsafe-destructive-migration
    op.drop_column("orders", "note")  # expect: unsafe-destructive-migration
    op.add_column("orders", sa.Column("org_id", sa.String(), nullable=False))  # expect: unsafe-destructive-migration
