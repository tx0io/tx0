SET SERVEROUTPUT ON
PROMPT Creating the package, it's quick
CREATE OR REPLACE PACKAGE emp_pkg AUTHID DEFINER AS
  g_count PLS_INTEGER := 0;
  e_bad EXCEPTION;
  PRAGMA EXCEPTION_INIT(e_bad, -20001);
  CURSOR c_emp (p_dept NUMBER) IS SELECT * FROM emp WHERE deptno = p_dept;
  TYPE t_names IS TABLE OF VARCHAR2(100) INDEX BY PLS_INTEGER;
  PROCEDURE raise_salary (p_id IN emp.empno%TYPE, p_pct IN NUMBER DEFAULT 10);
  FUNCTION total (p_dept NUMBER) RETURN NUMBER;
END emp_pkg;
/
CREATE OR REPLACE PACKAGE BODY emp_pkg AS
  PROCEDURE raise_salary (p_id IN emp.empno%TYPE, p_pct IN NUMBER DEFAULT 10) IS
    v_sal emp.sal%TYPE;
  BEGIN
    SELECT sal INTO v_sal FROM emp WHERE empno = p_id FOR UPDATE;
    IF v_sal IS NULL THEN
      RAISE e_bad;
    ELSIF v_sal > 1000 THEN
      v_sal := v_sal * (1 + p_pct / 100);
    ELSE
      NULL;
    END IF;
    UPDATE emp SET sal = v_sal WHERE empno = p_id;
    EXECUTE IMMEDIATE 'UPDATE audit SET n = n + 1 WHERE id = :1' USING p_id;
    g_count := g_count + 1;
  EXCEPTION
    WHEN NO_DATA_FOUND THEN
      dbms_output.put_line('missing ' || p_id);
    WHEN OTHERS THEN
      ROLLBACK;
      RAISE;
  END raise_salary;

  FUNCTION total (p_dept NUMBER) RETURN NUMBER IS
    v_total NUMBER := 0;
  BEGIN
    FOR r IN c_emp(p_dept) LOOP
      v_total := v_total + NVL(r.sal, 0);
      EXIT WHEN v_total > 1e6;
    END LOOP;
    <<outer>>
    FOR i IN 1 .. 10 LOOP
      CONTINUE outer WHEN MOD(i, 2) = 0;
    END LOOP;
    RETURN v_total;
  END;
END emp_pkg;
/
SELECT e.ename, d.dname FROM emp e, dept d WHERE e.deptno = d.deptno(+) AND ROWNUM <= 5;
