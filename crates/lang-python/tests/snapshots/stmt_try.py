try:
    risky()
except ValueError:
    pass
except (TypeError, KeyError) as error:
    log(error)
except OSError, EOFError:
    pass
except:
    raise
else:
    ok()
finally:
    cleanup()

try:
    pass
except* ValueError as group:
    pass
except* (TypeError, KeyError):
    pass

try:
    pass
finally:
    pass
