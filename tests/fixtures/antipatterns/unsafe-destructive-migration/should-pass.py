def upgrade():
    op.create_table(
        "audit_logs",
        sa.Column("id", sa.String(), primary_key=True),
        sa.Column("created_at", sa.DateTime(), nullable=False),
    )
    op.add_column("orders", sa.Column("org_id", sa.String(), nullable=True))
    op.add_column("orders", sa.Column("state", sa.String(), nullable=False, server_default="open"))
    op.create_index("ix_orders_org", "orders", ["org_id"], postgresql_concurrently=True)
