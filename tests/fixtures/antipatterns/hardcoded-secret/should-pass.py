import os

SLACK_BOT_TOKEN = os.environ["SLACK_BOT_TOKEN"]
JWT_SIGNING_SECRET = os.getenv("JWT_SIGNING_SECRET", "")
EXAMPLE_KEY = "replace_me"
DUMMY_PASSWORD = "example-password"
TOKEN_HEADER_NAME = "x-auth-token"
