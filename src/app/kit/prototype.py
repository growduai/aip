
# AIP v1 text adapter, appended to the approved module.
if __name__ == "__main__":
    import hashlib, json, pathlib, sys
    request = json.load(sys.stdin)
    response = dict(protocol=1, request_id=request["request_id"])
    try:
        if request["operation"] != "text.transform":
            raise ValueError("unsupported operation")
        result = transform(request["options"]["text"])
        if not isinstance(result, str):
            raise TypeError("expected text")
        output = pathlib.Path(request["output_dir"]) / "result.txt"
        output.parent.mkdir(parents=True, exist_ok=True)
        data = result.encode("utf-8")
        output.write_bytes(data)
        response.update(ok=True, artifacts=[dict(kind="document", path=output.as_posix(),
                                                sha256=hashlib.sha256(data).hexdigest())])
    except Exception:
        response.update(ok=False, error=dict(code="TRANSFORM_FAILED",
                                            message="文本转换失败", retryable=False))
    json.dump(response, sys.stdout)
