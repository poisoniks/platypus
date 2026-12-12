import traceback
from flask import Flask, jsonify

app = Flask(__name__)


@app.errorhandler(Exception)
def handle_error(err):
    return jsonify({"error": traceback.format_exc()}), 500  # expect: exposed-stack-trace


def start():
    app.run(host="0.0.0.0", port=5000, debug=True)  # expect: exposed-stack-trace
