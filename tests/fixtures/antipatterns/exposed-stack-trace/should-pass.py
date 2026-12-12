import logging
from flask import Flask, jsonify

app = Flask(__name__)
logger = logging.getLogger(__name__)


@app.errorhandler(Exception)
def handle_error(err):
    logger.exception("Unhandled error")
    return jsonify({"title": "Internal Server Error", "status": 500}), 500


def start():
    app.run(host="0.0.0.0", port=5000, debug=False)
